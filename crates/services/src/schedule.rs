//! The scheduled run (E04-REQ-33 to 38): an administrator saves an update time and the
//! installation's time zone, and the server starts the run of "Update now" by itself, once for each
//! day of that zone. The decisions are pure; the loop of the server only asks every few seconds.

use crate::days::{DEFAULT_ZONE, arrival, last_arrival, next_arrival, zone_named};
use crate::updates::RunKind;
use crate::updates::RunTask;
use crate::{Caller, Permission, Refusal, Services};
use jiff::Timestamp;
use jiff::civil::{Date, Time, time};
use jiff::tz::TimeZone;
use uuid::Uuid;

/// What the page proposes when an administrator turns scheduling on (E04-REQ-34).
pub const SUGGESTED_TIME: Time = time(6, 0, 0, 0);

/// What the "Data provider" page shows of the schedule (E04-REQ-38).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScheduleView {
    /// None: scheduling is off.
    pub time: Option<Time>,
    /// The installation's zone: the saved one, else Europe/Zurich.
    pub zone: String,
    /// The day and the time of the next scheduled run, in that zone; none while off.
    pub next: Option<(Date, Time)>,
    /// False when this server does not know the saved zone: no scheduled run starts.
    pub zone_known: bool,
}

/// PURE: the day of the zone whose scheduled run is due at `now`: its time has arrived, and not
/// before `since`, the last change of the schedule. A time saved after it waits for the next day.
/// A server that was stopped while the time arrived finds the day due at its start, and runs it at
/// once unless a finished run served it (E04-REQ-56): only the latest day, each security and rate
/// then resuming from its latest stored session.
pub(crate) fn due_day(
    time: Time,
    zone: &TimeZone,
    now: Timestamp,
    since: Timestamp,
) -> Option<Date> {
    let (day, at) = last_arrival(time, zone, now)?;
    (at >= since).then_some(day)
}

/// The update time as the page sends it, `06:00`: hours and minutes.
fn parse_time(text: &str) -> Option<Time> {
    let (hours, minutes) = text.trim().split_once(':')?;
    let two = |part: &str| (part.len() == 2).then(|| part.parse::<i8>().ok()).flatten();
    let (hours, minutes) = (two(hours)?, two(minutes)?);
    Time::new(hours, minutes, 0, 0).ok()
}

impl Services {
    pub async fn schedule(&self, caller: &Caller) -> Result<ScheduleView, Refusal> {
        caller.allowed(Permission::ManageProvider)?;
        let saved = self.store.schedule().await?;
        let zone_name = saved
            .as_ref()
            .map_or_else(|| DEFAULT_ZONE.to_string(), |s| s.zone.clone());
        let changed_at = saved.as_ref().map(|s| s.changed_at);
        let time = saved.and_then(|s| s.time);
        let zone = self.known_zone(&zone_name);
        let next = match (time, &zone, changed_at) {
            (Some(time), Some(zone), Some(changed_at)) => {
                self.next_run(time, zone, changed_at).await?
            }
            _ => None,
        };
        Ok(ScheduleView {
            time,
            zone: zone_name,
            next,
            zone_known: zone.is_some(),
        })
    }

    /// The run of a day that is due and not served yet, such as one that waits for a run going to
    /// end; else the next arrival of the time on a day that no run served yet.
    async fn next_run(
        &self,
        time: Time,
        zone: &TimeZone,
        changed_at: Timestamp,
    ) -> Result<Option<(Date, Time)>, Refusal> {
        let mut now = self.clock.now();
        let going = self.run_place.lock().await.going;
        let served = async |day| self.store.job().day_served(day, going).await;
        if let Some(day) = due_day(time, zone, now, changed_at)
            && !served(day).await?
        {
            let at = arrival(day, time, zone).map_or(time, |at| zone.to_datetime(at).time());
            return Ok(Some((day, at)));
        }
        // Today may be served already when the time moved later: then tomorrow.
        for _ in 0..2 {
            let Some((day, at)) = next_arrival(time, zone, now) else {
                return Ok(None);
            };
            if !served(day).await? {
                return Ok(Some((day, zone.to_datetime(at).time())));
            }
            now = at;
        }
        Ok(None)
    }

    /// Save the update time and the zone, or turn scheduling off with no time (E04-REQ-35, 37). It
    /// applies from the next arrival of the time; a run under way goes on to its end.
    pub async fn save_schedule(
        &self,
        caller: &Caller,
        time: Option<&str>,
        zone: &str,
    ) -> Result<(), Refusal> {
        let member = caller.allowed(Permission::ManageProvider)?.id;
        let time = match time {
            Some(text) => Some(parse_time(text).ok_or(Refusal::InvalidTime)?),
            None => None,
        };
        let zone = zone.trim();
        zone_named(zone).ok_or(Refusal::InvalidTimeZone)?;
        let now = self.clock.now();
        self.store.save_schedule(time, zone, member, now).await?;
        tracing::info!(
            on = time.is_some(),
            zone,
            "the schedule of the updates is saved"
        );
        Ok(())
    }

    /// Start the scheduled run if its time has arrived and no finished run served its day
    /// (E04-REQ-36, 56). To be asked every few seconds, and at once when the server starts: a day
    /// missed while it was stopped, or whose run was cut with it, runs then. A run going makes it
    /// wait: the next call tries again, until the day's run starts or the next day's time comes.
    pub async fn scheduled_update(&self) -> Result<Option<(Uuid, RunTask)>, Refusal> {
        let now = self.clock.now();
        let Some(saved) = self.store.schedule().await? else {
            return Ok(None);
        };
        let Some(time) = saved.time else {
            return Ok(None);
        };
        let Some(zone) = self.known_zone(&saved.zone) else {
            return Ok(None);
        };
        // Saved again unchanged, the time does not wait for its next arrival.
        let Some(day) = due_day(time, &zone, now, saved.changed_at) else {
            return Ok(None);
        };
        // The run of this server, if it serves the day, makes `start_run` refuse.
        if self.store.job().day_served(day, None).await? {
            return Ok(None);
        }
        match self
            .start_run(RunKind::Scheduled, None, Some(day), None)
            .await
        {
            Ok(started) => Ok(Some(started)),
            Err(Refusal::RunGoing { .. }) => Ok(None),
            Err(e) => Err(e),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_time_is_hours_and_minutes() {
        assert_eq!(parse_time("06:00"), Some(time(6, 0, 0, 0)));
        assert_eq!(parse_time("23:59"), Some(time(23, 59, 0, 0)));
        for wrong in [
            "", "6:00", "24:00", "25:00", "06:60", "06:00:00", "-1:00", "ab:cd",
        ] {
            assert_eq!(parse_time(wrong), None, "{wrong}");
        }
    }

    #[test]
    fn a_day_is_due_once_its_time_arrived_after_the_save() {
        let zone = zone_named("Europe/Zurich").unwrap();
        let at = |text: &str| text.parse::<Timestamp>().unwrap();
        let six = time(6, 0, 0, 0);
        let day = jiff::civil::date(2027, 1, 15);
        let since = at("2027-01-14T12:00:00Z");
        assert_eq!(due_day(six, &zone, at("2027-01-15T04:59:59Z"), since), None);
        assert_eq!(
            due_day(six, &zone, at("2027-01-15T05:00:00Z"), since),
            Some(day)
        );
        assert_eq!(
            due_day(six, &zone, at("2027-01-15T22:00:00Z"), since),
            Some(day)
        );
        // Saved after 06:00: tomorrow.
        let late = at("2027-01-15T06:00:00Z");
        assert_eq!(due_day(six, &zone, at("2027-01-15T07:00:00Z"), late), None);
        let tomorrow = jiff::civil::date(2027, 1, 16);
        assert_eq!(
            due_day(six, &zone, at("2027-01-16T05:00:00Z"), late),
            Some(tomorrow)
        );
    }
}
