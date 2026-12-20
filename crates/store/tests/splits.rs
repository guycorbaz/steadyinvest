//! The split feed in the database: which entry is new, which waits, and which rebases prices
//! (epic 4, story 2). The feeds are constructed.

use jiff::Timestamp;
use jiff::civil::Date;
use rust_decimal::Decimal;
use steadyinvest_store::testing::TestDatabase;
use steadyinvest_store::{
    FeedSplit, NewFact, NewMember, Profile, Rejection, SplitState, Store, StoreError,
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
            Ok::<_, StoreError>((profile, Vec::<NewFact>::new()))
        };
        let who = Some(self.anna);
        self.store
            .record_company(NESN, &feed(entries), "eodhd", who, at(now), figures)
            .await
            .unwrap();
        used
    }

    async fn states(&self) -> Vec<(String, i32, SplitState)> {
        let all = self.store.splits(NESN).await.unwrap();
        all.iter()
            .map(|s| (shown(&s.split), s.revision, s.state))
            .collect()
    }

    async fn waiting(&self) -> Vec<String> {
        let waiting = self.store.waiting_splits(Some(NESN)).await.unwrap();
        waiting.iter().map(|w| shown(&w.split)).collect()
    }

    async fn reject_the_waiting(&self, now: &str) -> Uuid {
        let waiting = self.store.waiting_splits(Some(NESN)).await.unwrap();
        assert_eq!(waiting.len(), 1);
        let id = waiting[0].id;
        assert_eq!(self.reject(id, now).await, Rejection::Done);
        id
    }

    async fn reject(&self, id: Uuid, now: &str) -> Rejection {
        let done = self.store.reject_split(id, self.anna, at(now)).await;
        done.unwrap()
    }

    /// As story 8 will write it.
    async fn confirm(&self, id: Uuid) {
        let anna = self.anna;
        let statement = format!(
            "INSERT INTO split_decisions VALUES ('{id}', 'confirmed', '{anna}', '2027-03-20T08:00Z')"
        );
        self.db.run_as_owner(&statement).await;
    }
}

fn shown(s: &FeedSplit) -> String {
    let (new, old) = (s.new_shares.normalize(), s.old_shares.normalize());
    format!("{} {new}:{old}", s.date)
}

/// E04-REQ-23 to 25 — before the day of the first fetch an entry is history, whenever it is seen;
/// from that day on it waits, whatever its ratio.
#[tokio::test]
async fn an_entry_waits_unless_it_is_older_than_the_first_fetch() {
    let here = Here::new().await;
    let old = [
        ("2001-06-11", "10", "1"),
        ("2008-06-30", "10", "1"),
        ("2027-03-13", "3", "2"),
    ];
    let used = here.fetch(&old, "2027-03-14T08:00:00Z").await;
    assert_eq!(
        used,
        ["2001-06-11 10:1", "2008-06-30 10:1", "2027-03-13 3:2"]
    );
    assert!(here.waiting().await.is_empty());

    let mut more = old.to_vec();
    more.extend([
        ("1999-01-04", "2", "1"),
        ("2027-03-14", "1.036", "1"),
        ("2027-03-15", "1.005000", "1.000000"),
        ("2031-01-06", "1", "3"),
    ]);
    let seen = "2027-03-16T09:00:00Z";
    let used = here.fetch(&more, seen).await;
    assert_eq!(used.len(), 4, "the one of 1999 is history too: {used:?}");
    let waiting = ["2027-03-14 1.036:1", "2027-03-15 1.005:1", "2031-01-06 1:3"];
    assert_eq!(here.waiting().await, waiting);
    let stored = here.store.splits(NESN).await.unwrap();
    let last = stored.last().unwrap();
    assert_eq!(
        (last.first_seen_at, last.state),
        (at(seen), SplitState::Waiting)
    );
    here.db.remove().await;
}

/// The same entry again records nothing, also as 4:2, also once rejected; one that leaves the feed
/// goes on waiting.
#[tokio::test]
async fn the_same_entry_is_recorded_and_decided_once() {
    let here = Here::new().await;
    let now = "2027-03-14T08:00:00Z";
    let later = "2027-03-16T08:00:00Z";
    here.fetch(&[], now).await;
    here.fetch(&[("2027-03-15", "2", "1")], later).await;
    here.fetch(&[("2027-03-15", "4", "2.0")], later).await;
    here.fetch(&[], later).await;
    assert_eq!(here.waiting().await, ["2027-03-15 2:1"]);
    let id = here.reject_the_waiting(later).await;
    assert_eq!(here.reject(id, later).await, Rejection::NotWaiting);
    assert_eq!(
        here.reject(Uuid::new_v4(), later).await,
        Rejection::NotWaiting
    );
    let used = here.fetch(&[("2027-03-15", "4", "2")], later).await;
    assert!(used.is_empty(), "a rejected split rebases nothing");
    let only = ("2027-03-15 2:1".to_string(), 1, SplitState::Rejected);
    assert_eq!(here.states().await, [only]);
    let decided = here.store.splits(NESN).await.unwrap()[0].decided.clone();
    assert_eq!(decided, Some(("Anna".to_string(), at(later))));
    here.db.remove().await;
}

/// A corrected ratio takes the place of the earlier one and waits; a decision holds for its ratio,
/// also when that ratio comes back.
#[tokio::test]
async fn a_corrected_ratio_waits_in_place_of_the_earlier_one() {
    let here = Here::new().await;
    let now = "2027-03-16T08:00:00Z";
    here.fetch(&[], "2027-03-14T08:00:00Z").await;
    here.fetch(&[("2027-03-15", "2", "1")], now).await;
    let replaced = here.store.waiting_splits(Some(NESN)).await.unwrap()[0].id;
    here.fetch(&[("2027-03-15", "20", "1")], now).await;
    assert_eq!(here.waiting().await, ["2027-03-15 20:1"]);
    assert_eq!(here.reject(replaced, now).await, Rejection::NotWaiting);
    here.reject_the_waiting(now).await;
    here.fetch(&[("2027-03-15", "2", "1")], now).await;
    assert_eq!(here.waiting().await, ["2027-03-15 2:1"], "nobody decided");
    let confirmed = here.store.waiting_splits(Some(NESN)).await.unwrap()[0].id;
    here.confirm(confirmed).await;
    let used = here.fetch(&[("2027-03-15", "20", "1")], now).await;
    assert!(here.waiting().await.is_empty(), "20:1 is rejected already");
    assert_eq!(used, ["2027-03-15 2:1"]);

    // A confirmed ratio stays in use while its correction waits.
    let used = here.fetch(&[("2027-03-15", "3", "1")], now).await;
    assert_eq!(used, ["2027-03-15 2:1"]);
    assert_eq!(here.waiting().await, ["2027-03-15 3:1"]);
    let last = here.store.waiting_splits(Some(NESN)).await.unwrap()[0].id;
    here.confirm(last).await;
    let used = here.fetch(&[("2027-03-15", "3", "1")], now).await;
    assert_eq!(used, ["2027-03-15 3:1"]);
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
            &feed(&[("2027-03-15", "2", "1")]),
            "eodhd",
            None,
            at("2027-03-14T08:00:00Z"),
            |_| Err(StoreError::Database(sqlx::Error::RowNotFound)),
        )
        .await;
    assert!(refused.is_err());
    assert!(here.states().await.is_empty());
    assert!(here.store.profile(NESN).await.unwrap().is_none());
    here.db.remove().await;
}
