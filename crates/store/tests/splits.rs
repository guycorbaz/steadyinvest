//! The split feed in the database: which entry is new, which waits, and which rebases prices
//! (epic 4, story 2). The feeds are constructed.

use jiff::Timestamp;
use jiff::civil::Date;
use rust_decimal::Decimal;
use steadyinvest_store::testing::TestDatabase;
use steadyinvest_store::{
    Confirmation, FeedSplit, NewFact, NewMember, OpenSplit, Profile, Rejection, SplitState, Store,
    StoreError,
};
use uuid::Uuid;

const NESN: &str = "NESN.SW";

fn at(text: &str) -> Timestamp {
    text.parse().unwrap()
}

/// `("2027-03-15", "2", "1")`: two new shares for an old one.
fn feed(entries: &[(&str, &str, &str)]) -> Vec<FeedSplit> {
    let one = |(date, new, old): &(&str, &str, &str)| FeedSplit {
        date: date.parse::<Date>().unwrap(),
        new_shares: new.parse::<Decimal>().unwrap(),
        old_shares: old.parse::<Decimal>().unwrap(),
    };
    entries.iter().map(one).collect()
}

struct Here {
    db: TestDatabase,
    store: Store,
    anna: Uuid,
}

impl Here {
    async fn new() -> Self {
        let db = TestDatabase::create().await;
        let store = db.store().await;
        let anna = Uuid::now_v7();
        let new = NewMember {
            id: anna,
            name: "Anna".to_string(),
            name_key: "anna".to_string(),
            password_hash: "x".to_string(),
            access_level: "administrator",
            language: "en",
        };
        let now = at("2027-03-01T08:00:00Z");
        assert!(store.add_first_member(&new, b"t", now).await.unwrap());
        Self { db, store, anna }
    }

    /// A member's fetch at that moment; the splits that its prices are rebased with.
    async fn fetch(&self, entries: &[(&str, &str, &str)], now: &str) -> Vec<String> {
        let mut used = Vec::new();
        let figures = |accepted: &[FeedSplit]| {
            used = accepted.iter().map(shown).collect();
            let profile = Profile {
                name: None,
                exchange: None,
                quote_currency: "CHF".to_string(),
                statement_currency: None,
                provider: "eodhd".to_string(),
                listing_subunit: None,
            };
            let high = NewFact {
                kind: "high_price".to_string(),
                period: "2020".to_string(),
                value: 96.into(),
                currency: "CHF".to_string(),
            };
            Ok::<_, StoreError>((profile, vec![high]))
        };
        let who = Some(self.anna);
        self.store
            .record_company(NESN, Some(&feed(entries)), "eodhd", who, at(now), figures)
            .await
            .unwrap();
        used
    }

    async fn states(&self, now: &str) -> Vec<(String, i32, SplitState)> {
        let all = self.store.splits(NESN, at(now)).await.unwrap();
        all.iter()
            .map(|s| (shown(&s.split), s.revision, s.state))
            .collect()
    }

    async fn open(&self, now: &str) -> Vec<(String, SplitState)> {
        let open = self.store.open_splits(Some(NESN), at(now)).await.unwrap();
        open.iter().map(|w| (shown(&w.split), w.state)).collect()
    }

    /// The only open entry.
    async fn only(&self, now: &str) -> OpenSplit {
        let mut open = self.store.open_splits(Some(NESN), at(now)).await.unwrap();
        assert_eq!(open.len(), 1, "{open:?}");
        open.remove(0)
    }

    async fn reject_the_waiting(&self, now: &str) -> Uuid {
        let id = self.only(now).await.id;
        assert_eq!(self.reject(id, now).await, Rejection::Done);
        id
    }

    async fn reject(&self, id: Uuid, now: &str) -> Rejection {
        let done = self.store.reject_split(id, self.anna, at(now)).await;
        done.unwrap()
    }

    /// As story 8 will write it.
    async fn confirm(&self, id: Uuid, listed: bool, now: &str) {
        let anna = self.anna;
        let statement = format!(
            "INSERT INTO split_decisions VALUES \
             (gen_random_uuid(), '{id}', 'confirmed', {listed}, '{anna}', '{now}')"
        );
        self.db.run_as_owner(&statement).await;
    }

    /// An empty study, or a figure typed by a member, at that moment.
    async fn type_a_figure(&self, now: &str) {
        self.db
            .run_as_owner(&format!(
                "INSERT INTO securities VALUES (gen_random_uuid(), '{NESN}', '{now}')"
            ))
            .await;
        self.db
            .run_as_owner(&format!(
                "INSERT INTO facts (id, security_id, kind, period, revision, value, currency, \
                 provider, first_seen_at) SELECT gen_random_uuid(), id, 'eps', '2026', 1, 4, 'CHF', \
                 'typed', '{now}' FROM securities"
            ))
            .await;
    }
}

fn shown(s: &FeedSplit) -> String {
    let (new, old) = (s.new_shares.normalize(), s.old_shares.normalize());
    format!("{} {new}:{old}", s.date)
}

use SplitState::*;

const DAY_14: &str = "2027-03-14T08:00:00Z";
const DAY_15: &str = "2027-03-15T08:00:00Z";
const DAY_16: &str = "2027-03-16T08:00:00Z";
const DAY_17: &str = "2027-03-17T08:00:00Z";
const DAY_18: &str = "2027-03-18T08:00:00Z";

fn open(entries: &[(&str, SplitState)]) -> Vec<(String, SplitState)> {
    entries.iter().map(|(s, w)| (s.to_string(), *w)).collect()
}

/// E04-REQ-23 to 25 — history is what the first feed lists and what is dated before the first
/// figure; any entry that comes later waits, whatever its date and its ratio.
#[tokio::test]
async fn only_the_first_feed_brings_history() {
    let here = Here::new().await;
    let old = [("2001-06-11", "10", "1"), ("2027-03-13", "3", "2")];
    let used = here.fetch(&old, DAY_14).await;
    assert_eq!(used, ["2001-06-11 10:1", "2027-03-13 3:2"]);
    assert!(here.open(DAY_14).await.is_empty());

    // The eve of the first fetch, listed two days later; 1999, added by the provider; small ratios.
    let mut more = old.to_vec();
    more.extend([
        ("1999-01-04", "2", "1"),
        ("2027-03-12", "1.036", "1"),
        ("2027-03-15", "1.005000", "1.000000"),
    ]);
    let used = here.fetch(&more, DAY_16).await;
    assert_eq!(used, ["2001-06-11 10:1", "2027-03-13 3:2"]);
    let waiting = [
        ("1999-01-04 2:1", Waiting),
        ("2027-03-12 1.036:1", Waiting),
        ("2027-03-15 1.005:1", Waiting),
    ];
    assert_eq!(here.open(DAY_16).await, open(&waiting));
    let stored = here.store.splits(NESN, at(DAY_16)).await.unwrap();
    assert_eq!(stored.last().unwrap().first_seen_at, at(DAY_16));
    here.db.remove().await;
}

/// A first feed without an entry is a first feed: what follows waits.
#[tokio::test]
async fn an_entry_after_an_empty_first_feed_waits() {
    let here = Here::new().await;
    here.fetch(&[], DAY_14).await;
    let used = here.fetch(&[("2008-06-30", "10", "1")], DAY_15).await;
    assert!(used.is_empty(), "{used:?}");
    assert_eq!(
        here.open(DAY_15).await,
        open(&[("2008-06-30 10:1", Waiting)])
    );
    here.db.remove().await;
}

/// The figures of a typed study are older than its first feed: a split dated since the first of
/// them waits, one dated before is history.
#[tokio::test]
async fn a_split_dated_after_the_first_typed_figure_waits() {
    let here = Here::new().await;
    here.type_a_figure("2027-03-01T08:00:00Z").await;
    let feed = [("2027-02-28", "3", "1"), ("2027-03-01", "2", "1")];
    let used = here.fetch(&feed, DAY_14).await;
    assert_eq!(used, ["2027-02-28 3:1"]);
    assert_eq!(
        here.open(DAY_14).await,
        open(&[("2027-03-01 2:1", Waiting)])
    );
    here.db.remove().await;
}

/// The same entry again records nothing, also as 4:2, also once rejected.
#[tokio::test]
async fn the_same_entry_is_recorded_and_decided_once() {
    let here = Here::new().await;
    here.fetch(&[], DAY_14).await;
    here.fetch(&[("2027-03-15", "2", "1")], DAY_16).await;
    here.fetch(&[("2027-03-15", "4", "2.0")], DAY_16).await;
    let id = here.reject_the_waiting(DAY_16).await;
    assert_eq!(here.reject(id, DAY_16).await, Rejection::NotWaiting);
    let unknown = here.reject(Uuid::new_v4(), DAY_16).await;
    assert_eq!(unknown, Rejection::NotWaiting);
    let used = here.fetch(&[("2027-03-15", "4", "2")], DAY_17).await;
    assert!(used.is_empty(), "a rejected split rebases nothing");
    let only = ("2027-03-15 2:1".to_string(), 1, Rejected);
    assert_eq!(here.states(DAY_17).await, [only]);
    let stored = here.store.splits(NESN, at(DAY_17)).await.unwrap();
    let anna = Some(("Anna".to_string(), at(DAY_16)));
    assert_eq!(stored[0].decided, anna);

    // Gone and back, the decision holds: it was given on a listed entry.
    here.fetch(&[], DAY_17).await;
    here.fetch(&[("2027-03-15", "2", "1")], DAY_18).await;
    assert!(here.open(DAY_18).await.is_empty());
    here.db.remove().await;
}

/// A corrected ratio takes the place of the earlier one and waits; a decision holds for its ratio,
/// also when that ratio comes back.
#[tokio::test]
async fn a_corrected_ratio_waits_in_place_of_the_earlier_one() {
    let here = Here::new().await;
    let now = DAY_16;
    here.fetch(&[], DAY_14).await;
    here.fetch(&[("2027-03-15", "2", "1")], now).await;
    let replaced = here.only(now).await.id;
    here.fetch(&[("2027-03-15", "20", "1")], now).await;
    assert_eq!(here.open(now).await, open(&[("2027-03-15 20:1", Waiting)]));
    assert_eq!(here.reject(replaced, now).await, Rejection::NotWaiting);
    here.reject_the_waiting(now).await;
    here.fetch(&[("2027-03-15", "2", "1")], now).await;
    let back = here.only(now).await;
    assert_eq!(shown(&back.split), "2027-03-15 2:1", "nobody decided");
    here.confirm(back.id, true, now).await;
    let used = here.fetch(&[("2027-03-15", "20", "1")], now).await;
    assert!(here.open(now).await.is_empty(), "20:1 is rejected already");
    assert_eq!(used, ["2027-03-15 2:1"]);

    // A confirmed ratio stays in use while its correction waits.
    let used = here.fetch(&[("2027-03-15", "3", "1")], now).await;
    assert_eq!(used, ["2027-03-15 2:1"]);
    let last = here.only(now).await;
    assert_eq!(shown(&last.split), "2027-03-15 3:1");
    here.confirm(last.id, true, now).await;
    let used = here.fetch(&[("2027-03-15", "3", "1")], now).await;
    assert_eq!(used, ["2027-03-15 3:1"]);
    here.db.remove().await;
}

/// The corrected ratio of a history entry is no history: it waits, and the earlier ratio stays in
/// use. Once the earlier ratio is back, nothing waits.
#[tokio::test]
async fn a_corrected_history_entry_waits() {
    let here = Here::new().await;
    here.fetch(&[("2024-06-01", "2", "1")], DAY_14).await;
    let used = here.fetch(&[("2024-06-01", "20", "1")], DAY_15).await;
    assert_eq!(used, ["2024-06-01 2:1"]);
    let waits = here.only(DAY_15).await;
    assert_eq!((waits.state, waits.in_use), (Waiting, false));
    assert_eq!(shown(&waits.split), "2024-06-01 20:1");
    let used = here.fetch(&[("2024-06-01", "2", "1")], DAY_16).await;
    assert_eq!(used, ["2024-06-01 2:1"]);
    assert!(here.open(DAY_16).await.is_empty());
    here.db.remove().await;
}

/// A history entry that leaves the feed waits as no longer listed and stays in use; it is history
/// again once listed again. It cannot be rejected: that would bring back highs and lows on the old
/// shares beside restated earnings (lead, 2026-12-20). An entry that only waited, and left the feed,
/// is rejected; listed again, it waits again: the reason of the rejection is gone.
#[tokio::test]
async fn a_withdrawn_history_entry_waits_and_stays_in_use_until_a_member_decides() {
    let here = Here::new().await;
    let split = [("2024-06-01", "2", "1")];
    here.fetch(&split, DAY_14).await;
    let used = here.fetch(&[], DAY_15).await;
    assert_eq!(used, ["2024-06-01 2:1"], "until a member decides");
    let waits = here.only(DAY_15).await;
    assert_eq!((waits.state, waits.in_use), (Unlisted, true));
    assert!(waits.suspends());
    assert_eq!(here.reject(waits.id, DAY_15).await, Rejection::InUse);
    let used = here.fetch(&[], DAY_15).await;
    assert_eq!(used, ["2024-06-01 2:1"], "the refusal changed nothing");
    assert_eq!(here.only(DAY_15).await.state, Unlisted);
    here.fetch(&split, DAY_16).await;
    assert!(here.open(DAY_16).await.is_empty());
    assert_eq!(here.states(DAY_16).await[0].2, History);

    let later = [("2024-06-01", "2", "1"), ("2027-03-16", "3", "1")];
    here.fetch(&later, DAY_16).await;
    here.fetch(&split, DAY_17).await;
    let gone = here.only(DAY_17).await;
    assert_eq!((gone.state, gone.in_use), (Unlisted, false));
    here.reject_the_waiting(DAY_17).await;
    let used = here.fetch(&later, DAY_18).await;
    assert_eq!(used, ["2024-06-01 2:1"], "{used:?}");
    let back = here.only(DAY_18).await;
    assert_eq!((back.state, back.in_use), (Waiting, false));
    here.reject_the_waiting(DAY_18).await;
    here.fetch(&later, DAY_18).await;
    assert!(here.open(DAY_18).await.is_empty(), "now for good");
    here.db.remove().await;
}

/// The provider lists the same ratio on two dates at once, then drops the first: once the second
/// is confirmed, the most recent decision wins and the first is replaced. While the first is
/// confirmed and listed, or once it is kept, the second is replaced: it neither waits nor suspends
/// the security, and cannot be confirmed beside it: never both in use (lead, 2026-12-21; review
/// of #335).
#[tokio::test]
async fn a_split_listed_on_two_dates_at_once_never_rebases_twice() {
    for kept in [false, true] {
        let here = Here::new().await;
        here.fetch(&[], DAY_14).await;
        let both = [("2027-03-10", "2", "1"), ("2027-03-12", "2", "1")];
        here.fetch(&both, DAY_14).await;
        let open = here
            .store
            .open_splits(Some(NESN), at(DAY_14))
            .await
            .unwrap();
        let (first, second) = (open[0].id, open[1].id);
        let confirm = async |id, now| {
            let done = here.store.confirm_split(id, here.anna, at(now)).await;
            done.unwrap()
        };
        assert_eq!(confirm(first, DAY_14).await, Confirmation::Done);
        assert_eq!(
            confirm(second, DAY_14).await,
            Confirmation::NotWaiting,
            "both listed, the first confirmed: the second is replaced"
        );
        assert!(here.open(DAY_14).await.is_empty());
        let used = here.fetch(&both[1..], DAY_15).await;
        assert_eq!(used, ["2027-03-10 2:1"], "until a member decides");
        if kept {
            assert_eq!(confirm(first, DAY_15).await, Confirmation::Done);
        }
        let second_confirmed = confirm(second, DAY_16).await;
        let used = here.fetch(&both[1..], DAY_16).await;
        let states: Vec<_> = here.states(DAY_16).await.into_iter().map(|s| s.2).collect();
        if kept {
            assert_eq!(second_confirmed, Confirmation::NotWaiting);
            assert_eq!(used, ["2027-03-10 2:1"]);
            assert_eq!(states, [Confirmed, Replaced]);
            assert!(here.open(DAY_16).await.is_empty());
        } else {
            assert_eq!(second_confirmed, Confirmation::Done);
            assert_eq!(used, ["2027-03-12 2:1"]);
            assert_eq!(states, [Replaced, Confirmed]);
            assert!(here.open(DAY_16).await.is_empty());
        }
        here.db.remove().await;
    }
}

/// Confirmed while listed, then no longer listed, then listed again after the other date was
/// confirmed: the most recent decision wins, and only it is in use (lead, 2026-12-21).
#[tokio::test]
async fn a_split_listed_again_after_its_other_date_was_confirmed_never_rebases_twice() {
    let here = Here::new().await;
    here.fetch(&[], DAY_14).await;
    let both = [("2027-03-10", "2", "1"), ("2027-03-12", "2", "1")];
    here.fetch(&both, DAY_14).await;
    let open = here
        .store
        .open_splits(Some(NESN), at(DAY_14))
        .await
        .unwrap();
    let (first, second) = (open[0].id, open[1].id);
    let confirm = async |id, now| {
        let done = here.store.confirm_split(id, here.anna, at(now)).await;
        done.unwrap()
    };
    assert_eq!(confirm(first, DAY_14).await, Confirmation::Done);
    here.fetch(&both[1..], DAY_15).await;
    assert_eq!(confirm(second, DAY_15).await, Confirmation::Done);
    let used = here.fetch(&both, DAY_16).await;
    assert_eq!(used, ["2027-03-12 2:1"]);
    let states: Vec<_> = here.states(DAY_16).await.into_iter().map(|s| s.2).collect();
    assert_eq!(states, [Replaced, Confirmed]);
    here.db.remove().await;
}

/// A history entry still listed, and the same ratio two days later waiting: a member may confirm
/// the later one, which replaces the history entry (lead, 2026-12-21).
#[tokio::test]
async fn confirming_beside_a_history_entry_replaces_it() {
    let here = Here::new().await;
    here.fetch(&[("2027-03-10", "2", "1")], DAY_14).await;
    let both = [("2027-03-10", "2", "1"), ("2027-03-12", "2", "1")];
    here.fetch(&both, DAY_15).await;
    let later = here.only(DAY_15).await;
    let done = here
        .store
        .confirm_split(later.id, here.anna, at(DAY_15))
        .await;
    assert_eq!(done.unwrap(), Confirmation::Done);
    let used = here.fetch(&both, DAY_16).await;
    assert_eq!(used, ["2027-03-12 2:1"]);
    let states: Vec<_> = here.states(DAY_16).await.into_iter().map(|s| s.2).collect();
    assert_eq!(states, [Replaced, Confirmed]);
    here.db.remove().await;
}

/// Three entries of one ratio, each within 31 days of the next but the ends 54 days apart: one
/// split, so one entry in use (lead, 2026-12-21); once a member confirmed one, the others of the
/// group are replaced, the middle one too: none waits nor suspends the security (review of #335).
#[tokio::test]
async fn a_chain_of_near_dates_is_one_split() {
    let here = Here::new().await;
    here.fetch(&[("2027-01-20", "2", "1")], DAY_14).await;
    let later = [("2027-02-15", "2", "1"), ("2027-03-15", "2", "1")];
    here.fetch(&later, DAY_15).await;
    let open = here
        .store
        .open_splits(Some(NESN), at(DAY_15))
        .await
        .unwrap();
    let last = open
        .iter()
        .find(|o| o.split.date.to_string() == "2027-03-15");
    let done = here
        .store
        .confirm_split(last.unwrap().id, here.anna, at(DAY_15))
        .await;
    assert_eq!(done.unwrap(), Confirmation::Done);
    let used = here.fetch(&later, DAY_16).await;
    assert_eq!(used, ["2027-03-15 2:1"]);
    let states: Vec<_> = here.states(DAY_16).await.into_iter().map(|s| s.2).collect();
    assert_eq!(states, [Replaced, Replaced, Confirmed]);
    assert!(
        here.store
            .open_splits(Some(NESN), at(DAY_16))
            .await
            .unwrap()
            .is_empty()
    );
    here.db.remove().await;
}

/// Two genuine splits of the same ratio, years apart: when the provider drops the old one and a
/// member confirms the new one, the old one is not taken for a moved split. It stays in use and
/// waits for a member (lead, 2026-12-20, second review).
#[tokio::test]
async fn a_split_of_the_same_ratio_years_later_never_replaces_the_old_one() {
    let here = Here::new().await;
    here.fetch(&[("2024-06-01", "2", "1")], DAY_14).await;
    let later = [("2027-03-16", "2", "1")];
    here.fetch(&later, DAY_15).await;
    let open = here
        .store
        .open_splits(Some(NESN), at(DAY_15))
        .await
        .unwrap();
    assert_eq!(open.len(), 2, "{open:?}");
    here.confirm(open[1].id, true, DAY_16).await;
    let used = here.fetch(&later, DAY_16).await;
    assert_eq!(used, ["2024-06-01 2:1", "2027-03-16 2:1"]);
    let old = here.only(DAY_16).await;
    assert_eq!((old.state, old.in_use), (Unlisted, true));
    here.db.remove().await;
}

/// A split that moves to another date gives a pair: the old entry, no longer listed, and the new
/// one. One of them alone rebases, before and after the confirmation of the new one.
#[tokio::test]
async fn a_split_that_moves_to_another_date_never_rebases_twice() {
    let here = Here::new().await;
    here.fetch(&[("2024-06-01", "2", "1")], DAY_14).await;
    let moved = [("2024-06-10", "4", "2")];
    let used = here.fetch(&moved, DAY_15).await;
    assert_eq!(used, ["2024-06-01 2:1"]);
    let pair = [("2024-06-01 2:1", Unlisted), ("2024-06-10 2:1", Waiting)];
    let shown_pair = here.open(DAY_15).await;
    assert_eq!(shown_pair[0], open(&pair)[0]);
    assert_eq!(shown_pair[1].1, Waiting);
    let new = here
        .store
        .open_splits(Some(NESN), at(DAY_15))
        .await
        .unwrap();
    here.confirm(new[1].id, true, DAY_16).await;
    let used = here.fetch(&moved, DAY_16).await;
    assert_eq!(used.len(), 1, "{used:?}");
    assert!(used[0].starts_with("2024-06-10"));
    assert!(here.open(DAY_16).await.is_empty());
    let states: Vec<_> = here.states(DAY_16).await.into_iter().map(|s| s.2).collect();
    assert_eq!(states, [Replaced, Confirmed]);
    here.db.remove().await;
}

/// A confirmed entry that leaves the feed waits too, unless a member confirms it as it is: no
/// longer listed, and still in use.
#[tokio::test]
async fn a_withdrawn_confirmed_entry_waits_again() {
    let here = Here::new().await;
    here.fetch(&[], DAY_14).await;
    here.fetch(&[("2027-03-15", "2", "1")], DAY_15).await;
    let id = here.only(DAY_15).await.id;
    here.confirm(id, true, DAY_15).await;
    let used = here.fetch(&[], DAY_16).await;
    assert_eq!(used, ["2027-03-15 2:1"]);
    let waits = here.only(DAY_16).await;
    assert_eq!((waits.state, waits.in_use), (Unlisted, true));
    here.confirm(id, false, DAY_17).await;
    let used = here.fetch(&[], DAY_17).await;
    assert_eq!(used, ["2027-03-15 2:1"]);
    assert!(here.open(DAY_17).await.is_empty());
    here.db.remove().await;
}

/// An entry dated in the future is announced: it waits from its day (UTC) on, and is not rejected
/// before. One withdrawn before its day never applied; one that left the feed since goes on
/// waiting.
#[tokio::test]
async fn an_announced_entry_waits_from_its_day_on() {
    let here = Here::new().await;
    here.fetch(&[], DAY_14).await;
    let feed = [("2027-03-16", "2", "1"), ("2027-03-17", "3", "1")];
    here.fetch(&feed, DAY_14).await;
    let announced = here
        .store
        .open_splits(Some(NESN), at(DAY_14))
        .await
        .unwrap();
    assert!(
        announced
            .iter()
            .all(|a| a.state == Announced && !a.suspends())
    );
    let first = announced[0].id;
    assert_eq!(here.reject(first, DAY_14).await, Rejection::Announced);
    assert!(
        here.store
            .job()
            .securities_held(at(DAY_14))
            .await
            .unwrap()
            .is_empty()
    );
    // The eve, one second before midnight; then the day itself, without a new feed.
    let eve = here.open("2027-03-15T23:59:59Z").await;
    assert_eq!(eve[0].1, Announced);
    let day = here.open("2027-03-16T00:00:00Z").await;
    assert_eq!((day[0].1, day[1].1), (Waiting, Announced));
    assert_eq!(
        here.store
            .job()
            .securities_held(at(DAY_16))
            .await
            .unwrap()
            .len(),
        1
    );

    here.fetch(&[], DAY_16).await;
    let left = here.open(DAY_18).await;
    assert_eq!(left, open(&[("2027-03-16 2:1", Unlisted)]));
    assert_eq!(here.states(DAY_18).await[1].2, Withdrawn);
    here.db.remove().await;
}

/// A fetch whose figures are refused stores nothing, its split feed neither.
#[tokio::test]
async fn a_refused_fetch_leaves_no_entry() {
    let here = Here::new().await;
    let refused = here
        .store
        .record_company(
            NESN,
            Some(&feed(&[("2027-03-15", "2", "1")])),
            "eodhd",
            None,
            at("2027-03-14T08:00:00Z"),
            |_| Err(StoreError::Database(sqlx::Error::RowNotFound)),
        )
        .await;
    assert!(refused.is_err());
    assert!(here.states(DAY_14).await.is_empty());
    assert!(here.store.profile(NESN).await.unwrap().is_none());
    here.db.remove().await;
}

/// Story 8 — the factor of a decision comes from what `judge` puts in use: 2 for 1 for a waiting
/// 2:1 split; 1 for 1 for one that replaces a history entry of the same split, or for "keep" of an
/// entry no longer listed whose figures rest on it. A confirmation prepared with another factor
/// is refused as changed, and records nothing.
#[tokio::test]
async fn the_factor_of_a_decision_follows_what_comes_into_use() {
    use steadyinvest_store::{Factor, LockTime, SplitConfirmation};
    let here = Here::new().await;
    here.fetch(&[("2027-03-10", "2", "1")], DAY_14).await;
    let both = [
        ("2027-03-10", "2", "1"),
        ("2027-03-12", "2", "1"),
        ("2027-03-13", "3", "1"),
    ];
    here.fetch(&both, DAY_15).await;
    let open = here
        .store
        .open_splits(Some(NESN), at(DAY_15))
        .await
        .unwrap();
    let id = |date: &str| {
        open.iter()
            .find(|o| o.split.date.to_string() == date)
            .unwrap()
            .id
    };
    let plan = async |split| {
        let plan = here.store.split_plan(split, here.anna, at(DAY_15)).await;
        plan.unwrap().unwrap()
    };
    let beside = plan(id("2027-03-12")).await;
    assert!(beside.factor.is_one(), "it replaces the history entry");
    assert_eq!(beside.accepted_after, feed(&[("2027-03-12", "2", "1")]));
    let three = plan(id("2027-03-13")).await;
    let by = |new: &str, old: &str| Factor {
        new: new.parse().unwrap(),
        old: old.parse().unwrap(),
    };
    assert_eq!(three.factor, by("3", "1"));
    assert_eq!(
        three.accepted_after,
        feed(&[("2027-03-10", "2", "1"), ("2027-03-13", "3", "1")])
    );

    let confirmation = |factor| SplitConfirmation {
        split: id("2027-03-13"),
        member: here.anna,
        at: LockTime {
            now: at(DAY_15),
            idle: jiff::SignedDuration::from_mins(15),
            gap: jiff::SignedDuration::ZERO,
        },
        factor: Some(factor),
        statements: None,
        study: None,
        holdings: None,
    };
    let decisions = here.db.digest("split_decisions").await;
    let refused = here
        .store
        .confirm_split_with(&confirmation(by("2", "1")))
        .await;
    assert_eq!(refused.unwrap(), Confirmation::Changed);
    assert_eq!(here.db.digest("split_decisions").await, decisions);
    // A study that the services prepared a revision for, and that the security has not (made or
    // gone during the fetch): changed, nothing recorded (review of #335).
    use steadyinvest_store::StudyRescale;
    let ghost = StudyRescale {
        study: Uuid::now_v7(),
        expected: 1,
        target: "split:2027-03-13:3:1:3:1",
        judgment: "{}",
        rationale: None,
        basis: "{}",
        typed: Vec::new(),
        provider: Vec::new(),
    };
    let with_ghost = SplitConfirmation {
        study: Some(ghost),
        ..confirmation(three.factor)
    };
    let refused = here.store.confirm_split_with(&with_ghost).await;
    assert_eq!(refused.unwrap(), Confirmation::Changed);
    assert_eq!(here.db.digest("split_decisions").await, decisions);
    let done = here
        .store
        .confirm_split_with(&confirmation(three.factor))
        .await;
    assert_eq!(done.unwrap(), Confirmation::Done);

    // The history entry no longer listed, in use: keeping it moves nothing.
    here.fetch(&both[1..], DAY_16).await;
    let open = here
        .store
        .open_splits(Some(NESN), at(DAY_16))
        .await
        .unwrap();
    let kept = open
        .iter()
        .find(|o| o.split.date.to_string() == "2027-03-10")
        .unwrap();
    assert_eq!((kept.state, kept.in_use), (SplitState::Unlisted, true));
    let keep = here.store.split_plan(kept.id, here.anna, at(DAY_16)).await;
    let keep = keep.unwrap().unwrap();
    assert!(keep.factor.is_one() && !keep.listed && keep.in_use);
    here.db.remove().await;
}

/// Review of #335, second pass — beside a confirmed split, only an entry dated near it is
/// replaced, never one linked to it through another entry: a stray entry 24 days after the
/// confirmed one is replaced, a genuine split 26 days after the stray one (50 after the confirmed)
/// still waits, the known limit of story 2. An announced entry is not replaced in silence.
#[tokio::test]
async fn only_an_entry_near_a_confirmed_split_is_replaced() {
    let here = Here::new().await;
    here.fetch(&[], DAY_14).await;
    let three = [
        ("2027-01-01", "2", "1"),
        ("2027-01-25", "2", "1"),
        ("2027-02-20", "2", "1"),
        ("2027-03-20", "2", "1"),
    ];
    here.fetch(&three, DAY_14).await;
    let open = here
        .store
        .open_splits(Some(NESN), at(DAY_14))
        .await
        .unwrap();
    let done = here
        .store
        .confirm_split(open[0].id, here.anna, at(DAY_14))
        .await;
    assert_eq!(done.unwrap(), Confirmation::Done);
    let states: Vec<_> = here.states(DAY_14).await.into_iter().map(|s| s.2).collect();
    assert_eq!(
        states,
        [Confirmed, Replaced, Waiting, SplitState::Announced]
    );
    here.db.remove().await;
}

/// Review of #335 — a split in use is dated by the latest member decision of its ratio on its date,
/// as `judge` reads it, also when the revision in use is a later one than the revision decided: 2:1
/// confirmed, corrected to 20:1 and rejected, then listed again as 2:1 in a new revision.
#[tokio::test]
async fn a_split_in_use_takes_the_latest_decision_of_its_ratio() {
    let here = Here::new().await;
    here.fetch(&[], DAY_14).await;
    here.fetch(&[("2027-03-15", "2", "1")], DAY_16).await;
    let first = here.only(DAY_16).await.id;
    let confirmed = "2027-03-16T09:00:00Z";
    here.confirm(first, true, confirmed).await;
    here.fetch(&[("2027-03-15", "20", "1")], DAY_17).await;
    here.reject_the_waiting(DAY_17).await;
    let used = here.fetch(&[("2027-03-15", "2", "1")], DAY_18).await;
    assert_eq!(used, ["2027-03-15 2:1"]);
    let in_use: Vec<i32> = here
        .store
        .splits(NESN, at(DAY_18))
        .await
        .unwrap()
        .iter()
        .filter(|s| s.in_use)
        .map(|s| s.revision)
        .collect();
    assert_eq!(in_use, [3], "the new revision is the one in use");
    let decided = here.store.decided_splits(NESN, at(DAY_18)).await.unwrap();
    let decided: Vec<_> = decided.iter().map(|(s, at)| (shown(s), *at)).collect();
    assert_eq!(
        decided,
        [("2027-03-15 2:1".to_string(), Some(at(confirmed)))]
    );
    here.db.remove().await;
}
