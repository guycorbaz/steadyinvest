//! The group's portfolio, story 1 (epic 5): bank accounts, deposits, withdrawals and transfers, and
//! the correction or cancellation of an entry by a reversal that keeps it. The rates of the bank
//! accounts' currencies come from the stand-in for EODHD; no test reaches the real service.

mod common;

use common::eodhd::closes;
use common::{caller, installation, member, set_up};
use jiff::SignedDuration;
use rust_decimal::Decimal;
use serde_json::Value;
use steadyinvest_services::{
    AccessLevel, Agent, Caller, CashRequest, PortfolioView, Refusal, Services, portfolio_json,
};
use uuid::Uuid;

struct Here {
    db: steadyinvest_store::testing::TestDatabase,
    services: Services,
    clock: std::sync::Arc<common::SetClock>,
    anna: Caller,
}

async fn here() -> Here {
    let (db, services, clock) = installation().await;
    let anna = caller(&services, &set_up(&services).await).await;
    Here {
        db,
        services,
        clock,
        anna,
    }
}

impl Here {
    async fn member(&self, name: &str, level: AccessLevel) -> Caller {
        let token = member(&self.services, &self.anna, name, level).await;
        caller(&self.services, &token).await
    }

    async fn page(&self) -> PortfolioView {
        self.services.portfolio(&self.anna).await.unwrap()
    }

    async fn json(&self) -> Value {
        portfolio_json(&self.page().await)
    }

    async fn account(&self, name: &str, currency: &str) -> Uuid {
        let done = self
            .services
            .create_bank_account(&self.anna, Uuid::now_v7(), name, currency)
            .await
            .unwrap();
        done.bank_account.unwrap()
    }

    async fn record(&self, who: &Caller, request: &CashRequest) -> Result<Vec<i32>, Refusal> {
        let done = self
            .services
            .record_entry(who, Uuid::now_v7(), request)
            .await?;
        Ok(done.entries)
    }

    /// The cash of each account, by name, as the page sends it.
    async fn cash(&self) -> Vec<(String, String)> {
        let page = self.json().await;
        page["accounts"]
            .as_array()
            .unwrap()
            .iter()
            .map(|a| {
                (
                    a["name"].as_str().unwrap().to_string(),
                    a["cash"].as_str().unwrap().to_string(),
                )
            })
            .collect()
    }

    /// The id of the entry of that number.
    async fn entry(&self, number: i32) -> Uuid {
        let page = self.page().await;
        page.entries.iter().find(|e| e.number == number).unwrap().id
    }

    async fn tables(&self) -> Vec<String> {
        let mut all = Vec::new();
        for table in [
            "bank_accounts",
            "bank_account_names",
            "portfolio_entries",
            "portfolio_commands",
        ] {
            all.push(self.db.digest(&format!("(SELECT * FROM {table})")).await);
        }
        all
    }
}

fn deposit(date: &str, amount: &str) -> CashRequest {
    CashRequest {
        kind: "deposit".to_string(),
        date: date.to_string(),
        amount: amount.to_string(),
        ..CashRequest::default()
    }
}

fn withdrawal(date: &str, amount: &str) -> CashRequest {
    CashRequest {
        kind: "withdrawal".to_string(),
        ..deposit(date, amount)
    }
}

fn transfer(date: &str, from: Uuid, amount: &str, to: Uuid, arriving: &str) -> CashRequest {
    CashRequest {
        kind: "transfer".to_string(),
        date: date.to_string(),
        bank_account: Some(from),
        amount: amount.to_string(),
        to_bank_account: Some(to),
        to_amount: Some(arriving.to_string()),
        member: None,
        ..CashRequest::default()
    }
}

/// E05-REQ-02, 03, 04, 05 — a bank account with its author; the bad names and currencies store
/// nothing; a rename keeps the earlier name with its author.
#[tokio::test]
async fn a_bank_account_has_a_unique_name_and_one_currency() {
    let here = here().await;
    let ubs = here.account("UBS CHF", "CHF").await;
    let before = here.tables().await;
    let create = async |name: &str, currency: &str| {
        here.services
            .create_bank_account(&here.anna, Uuid::now_v7(), name, currency)
            .await
    };
    assert!(matches!(
        create("", "CHF").await,
        Err(Refusal::InvalidBankAccountName { max: 60 })
    ));
    assert!(matches!(
        create(&"x".repeat(61), "CHF").await,
        Err(Refusal::InvalidBankAccountName { .. })
    ));
    assert!(matches!(
        create("ubs chf", "CHF").await,
        Err(Refusal::BankAccountNameTaken)
    ));
    for currency in ["chf", "CHFX", "CFH", "GBX", "XAU"] {
        assert!(matches!(
            create("Other", currency).await,
            Err(Refusal::InvalidBankAccountCurrency)
        ));
    }
    assert_eq!(here.tables().await, before, "nothing stored");

    let ben = here.member("Ben", AccessLevel::Studies).await;
    here.services
        .rename_bank_account(&ben, Uuid::now_v7(), ubs, "UBS club")
        .await
        .unwrap();
    let page = here.json().await;
    let account = &page["accounts"][0];
    assert_eq!(account["name"], "UBS club");
    assert_eq!(account["currency"], "CHF");
    let names: Vec<(&str, &str)> = account["names"]
        .as_array()
        .unwrap()
        .iter()
        .map(|n| (n["name"].as_str().unwrap(), n["by"].as_str().unwrap()))
        .collect();
    assert_eq!(names, [("UBS CHF", "Anna"), ("UBS club", "Ben")]);
    // The earlier name is free again; the name in use is not.
    here.account("UBS CHF", "USD").await;
    assert!(matches!(
        here.services
            .rename_bank_account(&here.anna, Uuid::now_v7(), ubs, "UBS chf")
            .await,
        Err(Refusal::BankAccountNameTaken)
    ));
    here.db.remove().await;
}

/// E05-REQ-06, 07, 08, 10, 15 — with one bank account and one open member, a deposit and a
/// withdrawal name neither, and the cash is 8,500.00 in the account and in total.
#[tokio::test]
async fn one_account_and_one_member_need_no_choice() {
    let here = here().await;
    let ubs = here.account("UBS CHF", "CHF").await;
    assert_eq!(
        here.record(&here.anna, &deposit("2027-03-01", "10000"))
            .await
            .unwrap(),
        [1]
    );
    assert_eq!(
        here.record(&here.anna, &withdrawal("2027-03-02", "1500"))
            .await
            .unwrap(),
        [2]
    );
    let page = here.json().await;
    assert_eq!(page["accounts"][0]["cash"], "8500.00");
    assert_eq!(page["accounts"][0]["cash_chf"], "8500.00");
    assert_eq!(page["total_chf"], "8500.00");
    assert_eq!(page["left_out"], serde_json::json!([]));
    let anna = here.anna.member().id.to_string();
    assert_eq!(page["only_member"], anna.as_str());
    let first = &page["entries"][1];
    assert_eq!(first["number"], 1);
    assert_eq!(first["kind"], "deposit");
    assert_eq!(first["money"]["account"]["id"], ubs.to_string().as_str());
    assert_eq!(first["money"]["amount"], "10000.00");
    assert_eq!(first["money"]["member"]["name"], "Anna");
    assert_eq!(first["author"], "Anna");
    assert_eq!(page["entries"][0]["money"]["kind"], "withdrawal");
    here.db.remove().await;
}

/// E05-REQ-06, 09, 10 — two accounts: the entry names one. Two open members: the deposit names
/// one, a member account; a closed account may be named; with one open member left, the form
/// names them without asking.
#[tokio::test]
async fn a_contributor_is_a_member_account() {
    let here = here().await;
    let ubs = here.account("UBS CHF", "CHF").await;
    here.account("PostFinance", "CHF").await;
    assert!(matches!(
        here.record(&here.anna, &deposit("2027-03-01", "100")).await,
        Err(Refusal::BankAccountNeeded)
    ));
    let ben = here.member("Ben", AccessLevel::Studies).await;
    let named = |member: Option<Uuid>| CashRequest {
        bank_account: Some(ubs),
        member,
        ..deposit("2027-03-01", "100")
    };
    let before = here.tables().await;
    assert!(matches!(
        here.record(&here.anna, &named(None)).await,
        Err(Refusal::MemberNeeded)
    ));
    assert!(matches!(
        here.record(&here.anna, &named(Some(ubs))).await,
        Err(Refusal::UnknownContributor)
    ));
    assert_eq!(here.tables().await, before);
    assert_eq!(here.page().await.only_member, None);
    here.record(&here.anna, &named(Some(ben.member().id)))
        .await
        .unwrap();
    here.services
        .close_member(&here.anna, ben.member().id)
        .await
        .unwrap();
    // Closed, Ben may still be paid out; Anna, alone open, is named without asking.
    here.record(
        &here.anna,
        &CashRequest {
            kind: "withdrawal".into(),
            ..named(Some(ben.member().id))
        },
    )
    .await
    .unwrap();
    here.record(&here.anna, &named(None)).await.unwrap();
    let page = here.json().await;
    assert_eq!(
        page["only_member"],
        here.anna.member().id.to_string().as_str()
    );
    let named: Vec<&str> = page["entries"]
        .as_array()
        .unwrap()
        .iter()
        .map(|e| e["money"]["member"]["name"].as_str().unwrap())
        .collect();
    assert_eq!(named, ["Anna", "Ben", "Ben"]);
    let closed: Vec<(&str, bool)> = page["members"]
        .as_array()
        .unwrap()
        .iter()
        .map(|m| (m["name"].as_str().unwrap(), m["closed"].as_bool().unwrap()))
        .collect();
    assert_eq!(closed, [("Anna", false), ("Ben", true)]);
    here.db.remove().await;
}

/// E05-REQ-11, 12 — an amount of 0, −5 or 10.005, and a day after today in the installation's
/// zone, store nothing; at 00:30 in Zurich, its new day is today although UTC is a day behind.
#[tokio::test]
async fn a_bad_amount_or_a_later_day_stores_nothing() {
    let here = here().await;
    here.account("UBS CHF", "CHF").await;
    let before = here.tables().await;
    for amount in ["0", "-5", "10.005", "ten"] {
        assert!(
            matches!(
                here.record(&here.anna, &deposit("2027-03-14", amount))
                    .await,
                Err(Refusal::InvalidAmount { decimals: 2 })
            ),
            "{amount}"
        );
    }
    match here.record(&here.anna, &deposit("2027-03-15", "10")).await {
        Err(Refusal::FutureDate { today }) => assert_eq!(today, "2027-03-14"),
        other => panic!("{other:?}"),
    }
    assert!(matches!(
        here.record(&here.anna, &deposit("15.03.2027", "10")).await,
        Err(Refusal::InvalidDate)
    ));
    assert!(matches!(
        here.record(
            &here.anna,
            &CashRequest {
                kind: "gift".into(),
                ..deposit("2027-03-14", "10")
            }
        )
        .await,
        Err(Refusal::InvalidInput { name: "kind" })
    ));
    assert_eq!(here.tables().await, before);
    // 2027-03-14T23:30Z is 00:30 on 15 March in Zurich.
    here.clock.advance(SignedDuration::from_mins(15 * 60 + 30));
    here.record(&here.anna, &deposit("2027-03-15", "10"))
        .await
        .unwrap();
    assert!(matches!(
        here.record(&here.anna, &deposit("2027-03-16", "10")).await,
        Err(Refusal::FutureDate { .. })
    ));
    here.db.remove().await;
}

/// E05-REQ-13, 14 — CHF 1,000 leave "UBS club" and USD 1,130 reach "UBS USD"; between two CHF
/// accounts, 1,000 leaving and 999 arriving are refused.
#[tokio::test]
async fn a_transfer_moves_cash_between_two_accounts() {
    let here = here().await;
    let club = here.account("UBS club", "CHF").await;
    let usd = here.account("UBS USD", "USD").await;
    let post = here.account("PostFinance", "CHF").await;
    here.record(
        &here.anna,
        &CashRequest {
            bank_account: Some(club),
            ..deposit("2027-03-01", "5000")
        },
    )
    .await
    .unwrap();
    here.record(
        &here.anna,
        &transfer("2027-03-02", club, "1000", usd, "1130"),
    )
    .await
    .unwrap();
    assert_eq!(
        here.cash().await,
        [
            ("UBS club".to_string(), "4000.00".to_string()),
            ("UBS USD".to_string(), "1130.00".to_string()),
            ("PostFinance".to_string(), "0.00".to_string()),
        ]
    );
    let before = here.tables().await;
    assert!(matches!(
        here.record(
            &here.anna,
            &transfer("2027-03-02", club, "1000", post, "999")
        )
        .await,
        Err(Refusal::TransferAmountsDiffer)
    ));
    assert!(matches!(
        here.record(
            &here.anna,
            &transfer("2027-03-02", club, "1000", club, "1000")
        )
        .await,
        Err(Refusal::SameBankAccount)
    ));
    assert_eq!(here.tables().await, before);
    let page = here.json().await;
    let moved = &page["entries"][0]["money"];
    assert_eq!(moved["account"]["name"], "UBS club");
    assert_eq!(moved["to_account"]["name"], "UBS USD");
    assert_eq!(
        (&moved["amount"], &moved["to_amount"]),
        (&Value::from("1000.00"), &Value::from("1130.00"))
    );
    here.db.remove().await;
}

/// E05-REQ-16 — a withdrawal of 2,000 dated before the deposit of 10,000 is recorded, and the
/// account is marked from its day until the deposit's.
#[tokio::test]
async fn negative_cash_is_recorded_and_marked() {
    let here = here().await;
    here.account("UBS CHF", "CHF").await;
    here.record(&here.anna, &withdrawal("2027-03-01", "2000"))
        .await
        .unwrap();
    let page = here.json().await;
    assert_eq!(page["accounts"][0]["cash"], "-2000.00");
    assert_eq!(
        page["accounts"][0]["negative"],
        serde_json::json!({ "from": "2027-03-01", "until": null })
    );
    here.record(&here.anna, &deposit("2027-03-05", "10000"))
        .await
        .unwrap();
    let page = here.json().await;
    assert_eq!(page["accounts"][0]["cash"], "8000.00");
    assert_eq!(
        page["accounts"][0]["negative"],
        serde_json::json!({ "from": "2027-03-01", "until": "2027-03-05" })
    );
    here.db.remove().await;
}

/// E05-REQ-17 to 21 — a correction adds a reversal naming the first entry and its author, and the
/// replacement, and keeps the first; a second correction or cancellation is refused, naming who
/// corrected it; a cancellation without a replacement brings the cash back.
#[tokio::test]
async fn a_correction_keeps_the_entry_it_corrects() {
    let here = here().await;
    here.account("UBS CHF", "CHF").await;
    let ben = here.member("Ben", AccessLevel::Studies).await;
    let first = CashRequest {
        member: Some(here.anna.member().id),
        ..deposit("2027-03-01", "10000")
    };
    here.record(&here.anna, &first).await.unwrap();
    let paid = CashRequest {
        member: Some(ben.member().id),
        ..withdrawal("2027-03-02", "1500")
    };
    here.record(&here.anna, &paid).await.unwrap();
    let deposit_id = here.entry(1).await;
    let before = here.tables().await;
    let corrected = CashRequest {
        amount: "12000".into(),
        ..first.clone()
    };
    assert!(matches!(
        here.services
            .correct_entry(&ben, Uuid::now_v7(), deposit_id, "  ", &corrected)
            .await,
        Err(Refusal::InvalidReason { max: 500 })
    ));
    assert!(matches!(
        here.services
            .correct_entry(&ben, Uuid::now_v7(), deposit_id, "x", &paid)
            .await,
        Err(Refusal::EntryKindDiffers)
    ));
    assert_eq!(here.tables().await, before);
    let done = here
        .services
        .correct_entry(&ben, Uuid::now_v7(), deposit_id, "typing error", &corrected)
        .await
        .unwrap();
    assert_eq!(done.entries, [3, 4]);
    assert_eq!(here.cash().await[0].1, "10500.00");
    let page = here.json().await;
    let entries = page["entries"].as_array().unwrap();
    assert_eq!(entries.len(), 4);
    let (replacement, reversal, first_entry) = (&entries[0], &entries[1], &entries[3]);
    assert_eq!(reversal["kind"], "reversal");
    assert_eq!(reversal["author"], "Ben");
    assert_eq!(reversal["reason"], "typing error");
    assert_eq!(reversal["reverses"]["number"], 1);
    assert_eq!(reversal["reverses"]["author"], "Anna");
    assert_eq!(reversal["replacement"]["number"], 4);
    // A reversal shows what the entry moved.
    assert_eq!(reversal["money"]["amount"], "10000.00");
    assert_eq!(replacement["money"]["amount"], "12000.00");
    assert_eq!(replacement["replaces"]["number"], 1);
    assert_eq!(first_entry["money"]["amount"], "10000.00");
    assert_eq!(first_entry["reversed_by"]["number"], 3);
    assert_eq!(first_entry["reversed_by"]["corrected"], true);

    for again in [
        here.services
            .correct_entry(&here.anna, Uuid::now_v7(), deposit_id, "again", &corrected)
            .await,
        here.services
            .cancel_entry(&here.anna, Uuid::now_v7(), deposit_id, "again")
            .await,
    ] {
        match again {
            Err(Refusal::AlreadyReversed { by, corrected, .. }) => {
                assert_eq!((by.as_str(), corrected), ("Ben", true));
            }
            other => panic!("{other:?}"),
        }
    }
    // A reversal itself is neither corrected nor cancelled.
    let reversal_id = here.entry(3).await;
    assert!(matches!(
        here.services
            .cancel_entry(&here.anna, Uuid::now_v7(), reversal_id, "no")
            .await,
        Err(Refusal::UnknownEntry)
    ));

    let withdrawal_id = here.entry(2).await;
    here.services
        .cancel_entry(&here.anna, Uuid::now_v7(), withdrawal_id, "paid twice")
        .await
        .unwrap();
    assert_eq!(here.cash().await[0].1, "12000.00");
    let page = here.json().await;
    assert_eq!(page["entries"][0]["replacement"], Value::Null);
    assert_eq!(page["entries"][0]["reverses"]["number"], 2);
    match here
        .services
        .correct_entry(&ben, Uuid::now_v7(), withdrawal_id, "x", &paid)
        .await
    {
        Err(Refusal::AlreadyReversed { by, corrected, .. }) => {
            assert_eq!((by.as_str(), corrected), ("Anna", false));
        }
        other => panic!("{other:?}"),
    }
    // The replacement is an entry like any other: it is corrected in its turn.
    let replacement_id = here.entry(4).await;
    here.services
        .cancel_entry(&ben, Uuid::now_v7(), replacement_id, "not ours")
        .await
        .unwrap();
    assert_eq!(here.cash().await[0].1, "0.00");
    here.db.remove().await;
}

/// E05-REQ-22 — the same deposit sent twice with one command key: one entry, and the second answer
/// equals the first, even once a check would refuse it; the key of another command is refused.
#[tokio::test]
async fn a_repeated_command_is_recorded_once() {
    let here = here().await;
    here.account("UBS CHF", "CHF").await;
    let key = Uuid::now_v7();
    let request = deposit("2027-03-01", "10000");
    let first = here
        .services
        .record_entry(&here.anna, key, &request)
        .await
        .unwrap();
    let ben = here.member("Ben", AccessLevel::Studies).await;
    // Ben is open now: without a contributor, a new deposit would be refused.
    let second = here
        .services
        .record_entry(&here.anna, key, &request)
        .await
        .unwrap();
    assert_eq!(first, second);
    assert_eq!(here.page().await.entries.len(), 1);
    let entry = here.entry(1).await;
    assert!(matches!(
        here.services
            .cancel_entry(&here.anna, key, entry, "x")
            .await,
        Err(Refusal::CommandKeyUsed)
    ));
    assert!(matches!(
        here.services.record_entry(&ben, key, &request).await,
        Err(Refusal::CommandKeyUsed)
    ));
    // Two requests at once with one key: one entry.
    let other = Uuid::now_v7();
    let request = CashRequest {
        member: Some(ben.member().id),
        ..request
    };
    let (a, b) = tokio::join!(
        here.services.record_entry(&here.anna, other, &request),
        here.services.record_entry(&here.anna, other, &request)
    );
    assert_eq!(a.unwrap(), b.unwrap());
    assert_eq!(here.page().await.entries.len(), 2);
    here.db.remove().await;
}

/// E05-REQ-23, 24, INV-14 — a read-only member reads the portfolio and changes nothing; a key of an
/// administrator neither reads nor changes it.
#[tokio::test]
async fn read_only_members_read_and_keys_reach_nothing() {
    let here = here().await;
    let ubs = here.account("UBS CHF", "CHF").await;
    here.record(&here.anna, &deposit("2027-03-01", "100"))
        .await
        .unwrap();
    let entry = here.entry(1).await;
    let jade = here.member("Jade", AccessLevel::ReadOnly).await;
    let key = here
        .services
        .create_agent_key(&here.anna, "Claude laptop", here.anna.member().id)
        .await
        .unwrap();
    let agent = here
        .services
        .agent_arrives(Some(&key.value))
        .await
        .unwrap()
        .caller
        .unwrap();
    assert!(matches!(agent, Caller::Agent(Agent { .. })));
    let page = here.services.portfolio(&jade).await.unwrap();
    assert!(!page.may_record);
    assert!(here.page().await.may_record);
    assert!(matches!(
        here.services.portfolio(&agent).await,
        Err(Refusal::NotAllowed)
    ));
    let before = here.tables().await;
    for who in [&jade, &agent] {
        let s = &here.services;
        let refused = [
            s.create_bank_account(who, Uuid::now_v7(), "Other", "CHF")
                .await,
            s.rename_bank_account(who, Uuid::now_v7(), ubs, "Other")
                .await,
            s.record_entry(who, Uuid::now_v7(), &deposit("2027-03-01", "1"))
                .await,
            s.correct_entry(who, Uuid::now_v7(), entry, "x", &deposit("2027-03-01", "1"))
                .await,
            s.cancel_entry(who, Uuid::now_v7(), entry, "x").await,
        ];
        for (i, r) in refused.into_iter().enumerate() {
            assert!(matches!(r, Err(Refusal::NotAllowed)), "{i}: {r:?}");
        }
    }
    assert_eq!(here.tables().await, before);
    here.db.remove().await;
}

/// INV-5 — the page carries every amount as a string, never a number.
#[tokio::test]
async fn amounts_travel_as_strings() {
    let here = here().await;
    here.account("UBS CHF", "CHF").await;
    here.record(&here.anna, &deposit("2027-03-01", "0.10"))
        .await
        .unwrap();
    here.record(&here.anna, &deposit("2027-03-01", "0.20"))
        .await
        .unwrap();
    let page = here.json().await;
    assert_eq!(page["accounts"][0]["cash"], "0.30");
    assert_eq!(page["total_chf"], "0.30");
    fn no_number(v: &Value, path: &str) {
        match v {
            Value::Number(n) => assert!(
                path.ends_with("number") || path.ends_with("entries"),
                "{path}: {n}"
            ),
            Value::Array(a) => a.iter().for_each(|x| no_number(x, path)),
            Value::Object(o) => o
                .iter()
                .for_each(|(k, x)| no_number(x, &format!("{path}.{k}"))),
            _ => {}
        }
    }
    no_number(&page, "");
    here.db.remove().await;
}

/// A movement of the model: the account, the day and the signed amount.
type Move = (usize, i64, Decimal);

/// A generator of numbers with a fixed seed: the same run each time.
struct Seed(u64);

impl Seed {
    fn below(&mut self, n: usize) -> usize {
        self.0 = self
            .0
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        ((self.0 >> 33) as usize) % n
    }
}

/// Epic Notes (high risk) — a replay of random deposits, withdrawals, transfers, corrections and
/// cancellations in random date order: the cash of each account is the plain sum of the entries
/// that stand, and its latest period below zero that of a plain walk through the days.
#[tokio::test]
async fn the_cash_is_the_plain_sum_of_the_entries_that_stand() {
    let here = here().await;
    let accounts = [
        here.account("A", "CHF").await,
        here.account("B", "CHF").await,
        here.account("C", "USD").await,
    ];
    // (account, day, signed amount) of each entry that stands, by its number.
    let mut model: Vec<(i32, Vec<Move>)> = Vec::new();
    let mut seed = Seed(20_261_222);
    let day = |d: i64| format!("2027-02-{:02}", d + 1);
    let cents = |seed: &mut Seed| Decimal::new(seed.below(500_000) as i64 + 1, 2);
    let anna = here.anna.member().id;
    for _ in 0..120 {
        let choice = seed.below(10);
        let standing: Vec<i32> = model.iter().map(|(n, _)| *n).collect();
        if choice >= 8 && !standing.is_empty() {
            let number = standing[seed.below(standing.len())];
            let id = here.entry(number).await;
            model.retain(|(n, _)| *n != number);
            if choice == 8 {
                here.services
                    .cancel_entry(&here.anna, Uuid::now_v7(), id, "random")
                    .await
                    .unwrap();
                continue;
            }
            let kind = here
                .page()
                .await
                .entries
                .iter()
                .find(|e| e.id == id)
                .unwrap()
                .kind
                .clone();
            let (a, d, amount) = (seed.below(3), seed.below(28) as i64, cents(&mut seed));
            let (request, moves) = match kind.as_str() {
                "transfer" => {
                    let b = (a + 1 + seed.below(2)) % 3;
                    let arriving = if accounts[a] == accounts[2] || accounts[b] == accounts[2] {
                        cents(&mut seed)
                    } else {
                        amount
                    };
                    (
                        transfer(
                            &day(d),
                            accounts[a],
                            &amount.to_string(),
                            accounts[b],
                            &arriving.to_string(),
                        ),
                        vec![(a, d, -amount), (b, d, arriving)],
                    )
                }
                k => {
                    let sign = if k == "deposit" {
                        Decimal::ONE
                    } else {
                        -Decimal::ONE
                    };
                    (
                        CashRequest {
                            kind: k.to_string(),
                            bank_account: Some(accounts[a]),
                            member: Some(anna),
                            ..deposit(&day(d), &amount.to_string())
                        },
                        vec![(a, d, sign * amount)],
                    )
                }
            };
            let done = here
                .services
                .correct_entry(&here.anna, Uuid::now_v7(), id, "random", &request)
                .await
                .unwrap();
            model.push((done.entries[1], moves));
            continue;
        }
        let (a, d, amount) = (seed.below(3), seed.below(28) as i64, cents(&mut seed));
        let (request, moves) = if choice < 4 {
            (
                CashRequest {
                    bank_account: Some(accounts[a]),
                    member: Some(anna),
                    ..deposit(&day(d), &amount.to_string())
                },
                vec![(a, d, amount)],
            )
        } else if choice < 6 {
            (
                CashRequest {
                    bank_account: Some(accounts[a]),
                    member: Some(anna),
                    ..withdrawal(&day(d), &amount.to_string())
                },
                vec![(a, d, -amount)],
            )
        } else {
            // Between A and B, what leaves arrives; with C, another amount arrives.
            let b = (a + 1 + seed.below(2)) % 3;
            let arriving = if a == 2 || b == 2 {
                cents(&mut seed)
            } else {
                amount
            };
            (
                transfer(
                    &day(d),
                    accounts[a],
                    &amount.to_string(),
                    accounts[b],
                    &arriving.to_string(),
                ),
                vec![(a, d, -amount), (b, d, arriving)],
            )
        };
        let numbers = here.record(&here.anna, &request).await.unwrap();
        model.push((numbers[0], moves));
    }
    let page = here.page().await;
    for (i, account) in accounts.iter().enumerate() {
        let moves: Vec<(i64, Decimal)> = model
            .iter()
            .flat_map(|(_, m)| m.iter())
            .filter(|(a, _, _)| *a == i)
            .map(|(_, d, x)| (*d, *x))
            .collect();
        let sum: Decimal = moves.iter().map(|(_, x)| *x).sum();
        let shown = page
            .accounts
            .iter()
            .find(|a| a.line.id == *account)
            .unwrap();
        assert_eq!(shown.cash, sum, "account {i}");
        // The latest period below zero: its first day, and the day the cash came back, if it did.
        let mut cash = Decimal::ZERO;
        let mut period: Option<(String, Option<String>)> = None;
        for d in 0..28 {
            let before = cash;
            cash += moves
                .iter()
                .filter(|(x, _)| *x == d)
                .map(|(_, a)| *a)
                .sum::<Decimal>();
            if cash < Decimal::ZERO && before >= Decimal::ZERO {
                period = Some((day(d), None));
            } else if cash >= Decimal::ZERO
                && before < Decimal::ZERO
                && let Some((_, until)) = period.as_mut()
            {
                *until = Some(day(d));
            }
        }
        assert_eq!(
            shown
                .negative
                .map(|(from, until)| (from.to_string(), until.map(|u| u.to_string()))),
            period,
            "account {i}"
        );
    }
    here.db.remove().await;
}

/// E05-REQ-41, 90 — a bank account in USD: before a run, its cash in CHF is "no rate" and the total
/// leaves it out; the run reads USDCHF, though no security uses USD, and then shows it.
#[tokio::test]
async fn the_rates_of_the_bank_accounts_are_read_by_every_run() {
    let stand_in = common::eodhd::here().await.with_key().await;
    let services = &stand_in.services;
    let anna = &stand_in.anna;
    let usd = services
        .create_bank_account(anna, Uuid::now_v7(), "UBS USD", "USD")
        .await
        .unwrap()
        .bank_account
        .unwrap();
    let chf = services
        .create_bank_account(anna, Uuid::now_v7(), "UBS CHF", "CHF")
        .await
        .unwrap()
        .bank_account
        .unwrap();
    for (account, amount) in [(usd, "1130"), (chf, "500")] {
        let request = CashRequest {
            bank_account: Some(account),
            ..deposit("2027-03-01", amount)
        };
        services
            .record_entry(anna, Uuid::now_v7(), &request)
            .await
            .unwrap();
    }
    let page = portfolio_json(&services.portfolio(anna).await.unwrap());
    assert_eq!(page["accounts"][0]["cash_chf"], Value::Null);
    assert_eq!(page["accounts"][0]["rate"], Value::Null);
    assert_eq!(page["total_chf"], "500.00");
    assert_eq!(page["left_out"], serde_json::json!(["UBS USD"]));
    // "Data provider" counts it among the currencies in use.
    let rates = services.update_state(anna).await.unwrap().rates;
    assert_eq!(
        rates
            .iter()
            .map(|r| r.currency.as_str())
            .collect::<Vec<_>>(),
        ["USD"]
    );
    stand_in
        .eodhd
        .serve_prices("USDCHF.FOREX", closes(&[("2027-03-12", "0.8815")]));
    let run = stand_in.update().await;
    assert!(run.rates_failed.is_empty(), "{:?}", run.rates_failed);
    let asked = stand_in.eodhd.seen();
    assert_eq!(
        asked
            .iter()
            .filter(|s| s.path == "eod/USDCHF.FOREX")
            .count(),
        1
    );
    let page = portfolio_json(&services.portfolio(anna).await.unwrap());
    // 1,130 × 0.8815 = 996.0950, to the cent.
    assert_eq!(page["accounts"][0]["cash_chf"], "996.10");
    assert_eq!(
        page["accounts"][0]["rate"],
        serde_json::json!({ "rate": "0.8815", "session": "2027-03-12" })
    );
    assert_eq!(page["accounts"][1]["rate"], Value::Null);
    assert_eq!(page["total_chf"], "1496.10");
    assert_eq!(page["left_out"], serde_json::json!([]));
    stand_in.db.remove().await;
}
