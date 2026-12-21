//! The day of a price and of a stamp, read in a zone. The age rule in trading days that this
//! module held for the desktop version gave way to the one stale rule of the server (E04-REQ-50:
//! more than 7 calendar days before today in the installation's zone,
//! `services::session_is_stale`), which marks the read copy through [`PriceOrigin::aged`]. What
//! stays is the reading of days: a price whose origin's **date cannot be read**
//! ([`price_date_known`]) counts as stale for the verdict gate (`form::price_to_gate_state`), and
//! the date **shown** for an origin is the day it stands for ([`price_date_shown`]).

use steadyinvest_contract::{PriceOrigin, Source, Timestamp};

/// A calendar date (proleptic Gregorian), as days since 1970-01-01.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Day(i64);

impl Day {
    /// `YYYY-MM-DD` (or the date part of an RFC 3339 stamp) → the day; `None` when malformed.
    pub fn parse(s: &str) -> Option<Day> {
        let d = s.get(..10)?;
        let b = d.as_bytes();
        if b.get(4) != Some(&b'-') || b.get(7) != Some(&b'-') {
            return None;
        }
        let y: i64 = d.get(..4)?.parse().ok()?;
        let m: i64 = d.get(5..7)?.parse().ok()?;
        let day: i64 = d.get(8..10)?.parse().ok()?;
        if !(1..=12).contains(&m) || day < 1 || day > days_in_month(y, m) {
            return None;
        }
        Some(Day(days_from_civil(y, m, day)))
    }

    /// The day of a calendar date.
    fn of_date(d: jiff::civil::Date) -> Day {
        Day(days_from_civil(
            i64::from(d.year()),
            i64::from(d.month()),
            i64::from(d.day()),
        ))
    }

    /// `JJ/MM/AAAA` — the day as the traceability and the study PDF print it.
    pub fn jj_mm_aaaa(self) -> String {
        self.formatted("%d/%m/%Y")
    }

    /// `JJ/MM` — the day without its year (the frozen verdict's and the provenance's short date).
    pub fn jj_mm(self) -> String {
        self.formatted("%d/%m")
    }

    /// `AAAA-MM-JJ` — the day in ISO form (the study list, the comparison's column dates).
    pub fn iso(self) -> String {
        self.formatted("%Y-%m-%d")
    }

    fn formatted(self, pattern: &str) -> String {
        jiff::Span::new()
            .try_days(self.0)
            .and_then(|days| jiff::civil::date(1970, 1, 1).checked_add(days))
            .map(|d| d.strftime(pattern).to_string())
            .unwrap_or_default()
    }
}

/// The time zone in which an app-clock stamp (RFC 3339 UTC) is read as a **day** — THE one
/// reading of a stamp's day, through [`DayZone::day_of`]. Owner decision (Guy 2026-10-03):
/// the day is counted in the owner's **local** time — a price typed at 00:30 in Zurich is
/// that day's, not the day before. Injected so tests never depend on the machine's zone.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DayZone {
    /// The machine's local time zone (`TimeZone::system`, its offset at each instant, so a summer
    /// stamp read in winter keeps its summer day) — the running app and the MCP server.
    Local,
    /// A fixed offset from UTC, in seconds east (tests; `0` is UTC).
    FixedSecondsEast(i32),
}

impl DayZone {
    /// UTC (a fixed zero offset).
    pub const UTC: DayZone = DayZone::FixedSecondsEast(0);

    /// The day of a stamp in this zone; a bare `YYYY-MM-DD` is already a day (taken as given);
    /// `None` when unreadable (or for an offset out of range).
    pub fn day_of(self, t: &Timestamp) -> Option<Day> {
        let Ok(at) = t.0.parse::<jiff::Timestamp>() else {
            return if t.0.len() == 10 {
                Day::parse(&t.0)
            } else {
                None
            };
        };
        Some(Day::of_date(self.local(at)?.date()))
    }

    /// The instant as this zone's wall clock shows it; `None` for an offset out of range.
    fn local(self, at: jiff::Timestamp) -> Option<jiff::civil::DateTime> {
        let zone = match self {
            DayZone::Local => jiff::tz::TimeZone::system(),
            DayZone::FixedSecondsEast(secs) => {
                jiff::tz::TimeZone::fixed(jiff::tz::Offset::from_seconds(secs).ok()?)
            }
        };
        Some(zone.to_datetime(at))
    }

    /// Today, from the injected clock's `now` — the same day reading as a price's.
    pub fn today(self, now: &Timestamp) -> Option<Day> {
        self.day_of(now)
    }

    /// The time of day (`HH:MM`) of an RFC 3339 stamp in this zone; `None` for a bare date or an
    /// unreadable stamp.
    pub fn hh_mm(self, t: &Timestamp) -> Option<String> {
        let at = t.0.parse::<jiff::Timestamp>().ok()?;
        Some(self.local(at)?.strftime("%H:%M").to_string())
    }

    /// THE shown date of a stamp (owner decision, Guy 2026-10-03: every user-visible timestamp in
    /// the owner's local time, read like the price's age): its day in this zone, written by
    /// `as_shown` (`Day::jj_mm_aaaa`, `Day::jj_mm`, `Day::iso`); an unreadable stamp passes
    /// through unchanged — a display transform, it never repairs a value.
    pub fn shown(self, t: &Timestamp, as_shown: fn(Day) -> String) -> String {
        self.day_of(t).map_or_else(|| t.0.clone(), as_shown)
    }
}

fn is_leap(y: i64) -> bool {
    (y % 4 == 0 && y % 100 != 0) || y % 400 == 0
}

fn days_in_month(y: i64, m: i64) -> i64 {
    match m {
        2 if is_leap(y) => 29,
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    }
}

/// Days since 1970-01-01 (H. Hinnant's `days_from_civil`).
fn days_from_civil(y: i64, m: i64, d: i64) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let mp = (m + 9) % 12;
    let doy = (153 * mp + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

/// The date the price stands for: the provider's session date when known (taken as given), else
/// the local day it was written ([`DayZone::day_of`]). `None` when unreadable (or for a `Derived`
/// origin, which a price never has).
pub fn price_day(origin: &PriceOrigin, zone: DayZone) -> Option<Day> {
    match (origin.source, &origin.session_date) {
        (Source::Provider, Some(session)) => Day::parse(session),
        (Source::Provider | Source::Manual, _) => zone.day_of(&origin.at),
        (Source::Derived, _) => None,
    }
}

/// Can the date this origin stands for be read at all ([`price_day`])? An unreadable one (a
/// malformed stamp or session date, or a `Derived` origin a price never has) is an **unknown
/// date**: stale, « date inconnue » (owner decision C, Guy
/// 2026-10-03). Readability is a property of the stamp, not of the zone — read in UTC here.
pub fn price_date_known(origin: &PriceOrigin) -> bool {
    price_day(origin, DayZone::UTC).is_some()
}

/// The date shown for a price's origin, `JJ/MM/AAAA`: THE day the age is counted from
/// ([`price_day`] in `zone` — the provider's session date as given, else the **local** day the
/// price was written), so « saisi le … » / « récupéré le … » never contradicts the age (owner
/// decision D, Guy 2026-10-03). `None` when the date cannot be read (« date inconnue »).
pub fn price_date_shown(origin: &PriceOrigin, zone: DayZone) -> Option<String> {
    price_day(origin, zone).map(Day::jj_mm_aaaa)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::form::tests::full_facts;
    use steadyinvest_contract::Freshness;

    const UTC: DayZone = DayZone::UTC;

    fn day(s: &str) -> Day {
        Day::parse(s).expect("a valid date")
    }

    fn origin(source: Source, at: &str, session: Option<&str>) -> PriceOrigin {
        PriceOrigin {
            source,
            at: Timestamp(at.to_string()),
            session_date: session.map(str::to_string),
            freshness: Freshness::Current,
            aged: false,
        }
    }

    #[test]
    fn dates_parse_strictly() {
        assert_eq!(day("1970-01-01"), Day(0));
        assert_eq!(day("2026-10-01T08:00:00Z"), day("2026-10-01"));
        assert_eq!(day("2024-02-29").0 + 1, day("2024-03-01").0, "leap day");
        for bad in [
            "",
            "2026-13-01",
            "2026-02-30",
            "2025-02-29",
            "2026/10/01",
            "abcd-ef-gh",
        ] {
            assert_eq!(Day::parse(bad), None, "{bad}");
        }
    }

    #[test]
    fn an_unreadable_origin_date_is_an_unknown_date() {
        let mut facts = full_facts();
        for unreadable in [
            origin(Source::Manual, "garbage", None),
            origin(Source::Provider, "2026-13-45T10:00:00Z", None),
            origin(Source::Provider, "2026-10-06T10:00:00Z", Some("not-a-date")),
            origin(Source::Derived, "2026-10-06T10:00:00Z", None),
        ] {
            assert!(!price_date_known(&unreadable), "{unreadable:?}");
            assert_eq!(price_date_shown(&unreadable, UTC), None);
            facts.price.as_mut().unwrap().origin = unreadable;
            // The verdict gate counts it stale.
            assert_eq!(
                crate::form::price_to_gate_state(facts.price.as_ref()),
                steadyinvest_core::verdict::GateState::Stale
            );
        }
        // A readable origin is fresh for the gate.
        facts.price.as_mut().unwrap().origin = origin(Source::Manual, "2026-10-06T10:00:00Z", None);
        assert_eq!(
            crate::form::price_to_gate_state(facts.price.as_ref()),
            steadyinvest_core::verdict::GateState::ValidatedFresh
        );
    }

    // Owner decision D (Guy 2026-10-03): the date shown for an origin is the day the age counts
    // from — the local day of the stamp, never its UTC date; a session date is shown as given.
    #[test]
    fn the_shown_origin_date_is_the_local_day_of_the_age() {
        let zurich_summer = DayZone::FixedSecondsEast(2 * 3600);
        let new_york = DayZone::FixedSecondsEast(-4 * 3600);
        // Typed at 00:30 in Zurich on Friday (22:30 UTC on Thursday).
        let typed = origin(Source::Manual, "2026-10-01T22:30:00Z", None);
        assert_eq!(
            price_date_shown(&typed, zurich_summer).as_deref(),
            Some("02/10/2026")
        );
        assert_eq!(price_date_shown(&typed, UTC).as_deref(), Some("01/10/2026"));
        // Fetched at 02:00 UTC on Friday = 22:00 on Thursday in New York.
        let fetched = origin(Source::Provider, "2026-10-02T02:00:00Z", None);
        assert_eq!(
            price_date_shown(&fetched, new_york).as_deref(),
            Some("01/10/2026")
        );
        // A provider session date: shown as given, whatever the zone.
        let close = origin(Source::Provider, "2026-10-02T23:30:00Z", Some("2026-10-02"));
        for zone in [UTC, zurich_summer, new_york] {
            assert_eq!(
                price_date_shown(&close, zone).as_deref(),
                Some("02/10/2026")
            );
        }
        assert_eq!(day("1970-01-01").jj_mm_aaaa(), "01/01/1970");
        assert_eq!(day("2024-02-29").jj_mm_aaaa(), "29/02/2024");
    }

    #[test]
    fn a_stamp_is_read_as_its_local_day() {
        let zurich_summer = DayZone::FixedSecondsEast(2 * 3600);
        let new_york = DayZone::FixedSecondsEast(-4 * 3600);
        let late = Timestamp("2026-10-01T22:30:00Z".to_string());
        assert_eq!(UTC.day_of(&late), Some(day("2026-10-01")));
        assert_eq!(
            zurich_summer.day_of(&late),
            Some(day("2026-10-02")),
            "00:30 in Zurich"
        );
        let early = Timestamp("2026-10-02T02:00:00Z".to_string());
        assert_eq!(
            new_york.day_of(&early),
            Some(day("2026-10-01")),
            "22:00 the evening before"
        );
        // A non-UTC stamp is converted too; a bare date is taken as given; garbage is unreadable.
        let offset = Timestamp("2026-10-02T01:00:00+02:00".to_string());
        assert_eq!(UTC.day_of(&offset), Some(day("2026-10-01")));
        assert_eq!(
            new_york.day_of(&Timestamp("2026-10-02".to_string())),
            Some(day("2026-10-02"))
        );
        assert_eq!(UTC.day_of(&Timestamp("garbage".to_string())), None);
        assert_eq!(
            DayZone::FixedSecondsEast(100_000).day_of(&late),
            None,
            "an offset out of range"
        );
        // The real local zone reads some day (which one depends on the machine — not asserted).
        assert!(DayZone::Local.day_of(&late).is_some());
        // A price typed at 23:30 UTC on Thursday is Friday's in Zurich.
        let typed = origin(Source::Manual, "2026-10-01T23:30:00Z", None);
        assert_eq!(price_day(&typed, zurich_summer), Some(day("2026-10-02")));
        assert_eq!(price_day(&typed, UTC), Some(day("2026-10-01")));
        // The provider's session date is a date: no zone moves it.
        let close = origin(Source::Provider, "2026-10-02T23:30:00Z", Some("2026-10-02"));
        assert_eq!(price_day(&close, zurich_summer), Some(day("2026-10-02")));
    }
}
