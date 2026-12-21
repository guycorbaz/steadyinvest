//! One day: the days of the server and its moments due each day, in the installation's time zone
//! (epic Notes, 2026-12-18, "one day"). Every "today" of the server comes from here: the typed
//! price, the age of a price ("Refresh price", the watchlist, the verdict bar), the PDF, the
//! nightly backup and the scheduled run (E04-REQ-39). The provider day (`calls::provider_day`) is
//! the day of EODHD, in UTC, and the day from which an announced split applies stays UTC (epic
//! Notes, 2026-12-20).

use crate::{Refusal, Services};
use jiff::civil::{Date, Time};
use jiff::tz::{Disambiguation, TimeZone};
use jiff::{Timestamp, ToSpan};

/// The zone until an administrator saves one.
pub const DEFAULT_ZONE: &str = "Europe/Zurich";

/// PURE: the day of `now` in `zone`.
pub fn day_of(now: Timestamp, zone: &TimeZone) -> Date {
    zone.to_datetime(now).date()
}

/// PURE: the moment at which `time` arrives on `day` in `zone`: the first moment at or after it.
/// On the night the clock goes forward, 02:30 does not exist and arrives as 03:30; on the night an
/// hour repeats, it arrives the first time. Each day has exactly one such moment.
pub fn arrival(day: Date, time: Time, zone: &TimeZone) -> Option<Timestamp> {
    let ambiguous = zone.to_ambiguous_timestamp(day.to_datetime(time));
    ambiguous.disambiguate(Disambiguation::Compatible).ok()
}

/// PURE: the latest day whose `time` has arrived at `now`, with that moment.
pub fn last_arrival(time: Time, zone: &TimeZone, now: Timestamp) -> Option<(Date, Timestamp)> {
    let today = day_of(now, zone);
    [Some(today), today.checked_sub(1.day()).ok()]
        .into_iter()
        .flatten()
        .filter_map(|day| Some((day, arrival(day, time, zone)?)))
        .find(|(_, at)| *at <= now)
}

/// PURE: the first day whose `time` arrives after `now`, with that moment.
pub fn next_arrival(time: Time, zone: &TimeZone, now: Timestamp) -> Option<(Date, Timestamp)> {
    let today = day_of(now, zone);
    [Some(today), today.checked_add(1.day()).ok()]
        .into_iter()
        .flatten()
        .filter_map(|day| Some((day, arrival(day, time, zone)?)))
        .find(|(_, at)| *at > now)
}

/// A name of the IANA database that this server knows, such as Europe/Zurich.
pub(crate) fn zone_named(name: &str) -> Option<TimeZone> {
    let name = name.trim();
    if name.is_empty() || name.len() > 64 {
        return None;
    }
    TimeZone::get(name).ok()
}

/// The zone in which the server counts the days.
#[derive(Debug, Clone)]
pub struct Days {
    pub zone: TimeZone,
    /// The saved name that this server does not know: the days are then counted in Europe/Zurich,
    /// and the pages that show a day computed from today say so.
    pub unknown: Option<String>,
}

impl Days {
    /// PURE: the day of `now` in this zone.
    pub fn of(&self, now: Timestamp) -> Date {
        day_of(now, &self.zone)
    }
}

impl Services {
    /// The zone of the days, and the saved name when the server does not know it.
    pub async fn days(&self) -> Result<Days, Refusal> {
        let (name, zone) = self.zone().await?;
        let unknown = zone_named(&name).is_none().then_some(name);
        Ok(Days { zone, unknown })
    }

    /// The installation's time zone: the one saved with the schedule, else Europe/Zurich. A saved
    /// name that this server does not know (a database changed by an update of the image) counts
    /// as Europe/Zurich for "today", is said once in the log, and the page names it; no scheduled
    /// run starts until a known zone is saved.
    pub(crate) async fn zone(&self) -> Result<(String, TimeZone), Refusal> {
        let saved = self.store.schedule().await?;
        let name = saved.map_or_else(|| DEFAULT_ZONE.to_string(), |s| s.zone);
        let zone = self.known_zone(&name).unwrap_or_else(default_zone);
        Ok((name, zone))
    }

    /// The zone of that name, if this server knows it; an unknown one is said once in the log.
    pub(crate) fn known_zone(&self, name: &str) -> Option<TimeZone> {
        let zone = zone_named(name);
        let mut said = self.unknown_zone.lock().unwrap_or_else(|e| e.into_inner());
        match &zone {
            Some(_) => *said = None,
            None if said.as_deref() != Some(name) => {
                tracing::error!(
                    zone = name,
                    "the saved time zone is unknown to this server: no scheduled run starts"
                );
                *said = Some(name.to_string());
            }
            None => {}
        }
        zone
    }

    /// Today in the installation's time zone.
    pub async fn today(&self) -> Result<Date, Refusal> {
        Ok(self.days().await?.of(self.clock.now()))
    }
}

fn default_zone() -> TimeZone {
    zone_named(DEFAULT_ZONE).unwrap_or(TimeZone::UTC)
}

#[cfg(test)]
mod tests {
    use super::*;
    use jiff::civil::{date, time};

    fn zurich() -> TimeZone {
        zone_named(DEFAULT_ZONE).expect("the bundled database knows it")
    }

    fn at(text: &str) -> Timestamp {
        text.parse().unwrap()
    }

    #[test]
    fn a_time_arrives_once_on_each_day_also_when_the_clock_changes() {
        let zone = zurich();
        for (day, time, arrives) in [
            // Winter, summer.
            (date(2027, 1, 15), time(6, 0, 0, 0), "2027-01-15T05:00:00Z"),
            (date(2027, 7, 15), time(6, 0, 0, 0), "2027-07-15T04:00:00Z"),
            // 02:30 does not exist on 28 March 2027: 03:30 summer time.
            (date(2027, 3, 28), time(2, 30, 0, 0), "2027-03-28T01:30:00Z"),
            // 02:30 comes twice on 31 October 2027: the first time, still summer time.
            (
                date(2027, 10, 31),
                time(2, 30, 0, 0),
                "2027-10-31T00:30:00Z",
            ),
        ] {
            assert_eq!(arrival(day, time, &zone), Some(at(arrives)), "{day} {time}");
        }
    }

    #[test]
    fn the_last_and_next_arrival_are_on_either_side_of_now() {
        let zone = zurich();
        let six = time(6, 0, 0, 0);
        let last = last_arrival(six, &zone, at("2027-01-15T04:59:59Z")).unwrap();
        assert_eq!(last, (date(2027, 1, 14), at("2027-01-14T05:00:00Z")));
        let last = last_arrival(six, &zone, at("2027-01-15T05:00:00Z")).unwrap();
        assert_eq!(last, (date(2027, 1, 15), at("2027-01-15T05:00:00Z")));
        let next = next_arrival(six, &zone, at("2027-01-15T05:00:00Z")).unwrap();
        assert_eq!(next, (date(2027, 1, 16), at("2027-01-16T05:00:00Z")));
        // Late in the evening of the zone: the day is still the 15th, already the 16th in UTC.
        let late = time(23, 30, 0, 0);
        let last = last_arrival(late, &zone, at("2027-01-16T00:10:00Z")).unwrap();
        assert_eq!(last, (date(2027, 1, 15), at("2027-01-15T22:30:00Z")));
        // The repeated hour: the second 02:30 is no new arrival.
        let half = time(2, 30, 0, 0);
        let second = at("2027-10-31T01:30:00Z");
        assert_eq!(
            last_arrival(half, &zone, second).unwrap(),
            (date(2027, 10, 31), at("2027-10-31T00:30:00Z"))
        );
        assert_eq!(
            next_arrival(half, &zone, second).unwrap().0,
            date(2027, 11, 1)
        );
    }

    #[test]
    fn only_names_of_the_database_are_zones() {
        assert!(zone_named("Europe/Zurich").is_some());
        assert!(zone_named("America/New_York").is_some());
        for wrong in [
            "",
            "Mars/Olympus",
            "+01:00",
            "CET-1CEST",
            "../../etc/passwd",
        ] {
            assert!(zone_named(wrong).is_none(), "{wrong}");
        }
    }
}
