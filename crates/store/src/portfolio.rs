//! The group's portfolio (epic 5, stories 1 to 3): bank accounts, their names, the entries of
//! their cash, the buys and sells of securities, and the opening balances of a group that starts
//! with holdings and cash. Everything is only added: a rename adds a name, a correction or a cancellation adds a
//! reversal that names the entry it reverses (INV-4, AD-9). Every change is written under one lock
//! of the portfolio, so that the numbers of the entries follow one another and an entry is reversed
//! once.

use crate::splits::{FeedSplit, none_left, shares_of, units_per_share};
use crate::updates::{JobStore, RATE_QUOTE, StoredRate};
use crate::{Store, StoreError};
use jiff::Timestamp;
use jiff::civil::Date;
use jiff_sqlx::ToSqlx;
use rust_decimal::Decimal;
use sqlx::{PgConnection, Row};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use uuid::Uuid;

/// The changes of the portfolio are written one at a time.
const LOCK_PORTFOLIO: i64 = 7_305_823;

/// The kinds of entry of this story; later stories add theirs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CashKind {
    Deposit,
    Withdrawal,
    Transfer,
    /// Cash that a bank account held when the group started, with its contributor (E05-REQ-43).
    OpeningCash,
}

impl CashKind {
    pub fn code(self) -> &'static str {
        match self {
            Self::Deposit => "deposit",
            Self::Withdrawal => "withdrawal",
            Self::Transfer => "transfer",
            Self::OpeningCash => "opening_cash",
        }
    }
}

/// An entry of cash, checked: a deposit or a withdrawal names its member, a transfer the bank
/// account it reaches and the amount arriving.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CashEntry {
    pub kind: CashKind,
    pub date: Date,
    pub account: Uuid,
    pub amount: Decimal,
    pub to_account: Option<Uuid>,
    pub to_amount: Option<Decimal>,
    pub member: Option<Uuid>,
}

/// A buy or a sell (E05-REQ-26, 27).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TradeKind {
    Buy,
    Sell,
}

impl TradeKind {
    pub fn code(self) -> &'static str {
        match self {
            Self::Buy => "buy",
            Self::Sell => "sell",
        }
    }
}

/// The rate to CHF of a bank account's currency on a trade date, kept with the trade: stored, with
/// its session, or typed by the member, without (E05-REQ-35, 36).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TradeRate {
    pub rate: Decimal,
    /// None when the member typed it.
    pub session: Option<Date>,
}

/// A trade, checked: the settled amount is in the bank account's currency, the price in the quote
/// currency; no rate for a bank account in CHF.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TradeEntry {
    pub kind: TradeKind,
    pub date: Date,
    pub account: Uuid,
    pub security: Uuid,
    pub quote_currency: String,
    pub quantity: Decimal,
    pub price: Decimal,
    pub fees: Decimal,
    pub amount: Decimal,
    pub rate: Option<TradeRate>,
}

/// A holding that a bank account held when the group started, checked (E05-REQ-42): its total
/// cost in the quote currency and in CHF, as the member typed them; it moves no cash.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OpeningHolding {
    pub date: Date,
    pub account: Uuid,
    pub security: Uuid,
    pub quote_currency: String,
    pub quantity: Decimal,
    pub cost: Decimal,
    pub cost_chf: Decimal,
}

/// A dividend, a fee or other income (E05-REQ-56, 64, 65).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IncomeKind {
    Dividend,
    Fee,
    OtherIncome,
}

impl IncomeKind {
    pub fn code(self) -> &'static str {
        match self {
            Self::Dividend => "dividend",
            Self::Fee => "fee",
            Self::OtherIncome => "other_income",
        }
    }
}

/// What a dividend says beyond its amount settled (E05-REQ-56 to 59): its gross amount and the tax
/// withheld in the dividend's currency, as the bank's statement gives them, and the country that
/// withheld it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DividendFacts {
    pub security: Uuid,
    pub currency: String,
    pub gross: Decimal,
    pub withheld: Decimal,
    pub country: String,
    pub ex_date: Option<Date>,
}

/// Other income marked as a withholding refund (E05-REQ-66): its country, and the dividend it
/// refunds if the member names one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Refund {
    pub country: String,
    pub dividend: Option<Uuid>,
}

/// A dividend, a fee or other income, checked: its amount is in the bank account's currency; a
/// dividend keeps the rate to CHF of its pay date as a trade keeps that of its trade date (none in
/// CHF); a fee and other income say what they are for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IncomeEntry {
    pub kind: IncomeKind,
    pub date: Date,
    pub account: Uuid,
    pub amount: Decimal,
    pub rate: Option<TradeRate>,
    pub dividend: Option<DividendFacts>,
    pub description: Option<String>,
    /// Other income: `Some` when it is a withholding refund.
    pub refund: Option<Refund>,
}

/// A new entry, checked.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PortfolioEntry {
    Cash(CashEntry),
    Trade(TradeEntry),
    Opening(OpeningHolding),
    Income(IncomeEntry),
}

impl PortfolioEntry {
    pub fn code(&self) -> &'static str {
        match self {
            Self::Cash(c) => c.kind.code(),
            Self::Trade(t) => t.kind.code(),
            Self::Opening(_) => "opening_holding",
            Self::Income(i) => i.kind.code(),
        }
    }

    /// What the entry changes of a security's quantity, as the checks of the quantities read it;
    /// none for an entry of cash.
    fn held(&self) -> Option<Held> {
        match self {
            Self::Cash(_) | Self::Income(_) => None,
            Self::Trade(t) => Some(Held {
                account: t.account,
                security: t.security,
                currency: t.quote_currency.clone(),
                date: t.date,
                quantity: match t.kind {
                    TradeKind::Buy => t.quantity,
                    TradeKind::Sell => -t.quantity,
                },
            }),
            Self::Opening(o) => Some(Held {
                account: o.account,
                security: o.security,
                currency: o.quote_currency.clone(),
                date: o.date,
                quantity: o.quantity,
            }),
        }
    }
}

/// A change of the portfolio, checked.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PortfolioCommand {
    CreateAccount {
        name: String,
        name_key: String,
        currency: String,
    },
    Rename {
        account: Uuid,
        name: String,
        name_key: String,
    },
    Record(PortfolioEntry),
    Correct {
        entry: Uuid,
        reason: String,
        replacement: PortfolioEntry,
    },
    Cancel {
        entry: Uuid,
        reason: String,
    },
    /// E05-REQ-67, 71, 72 — a trailing stop of a held security set, or changed, to `percentage`
    /// on `date`; removed when `percentage` is `None`. The club's rule, not part of the NAIC method
    /// (INV-7).
    Stop {
        security: Uuid,
        date: Date,
        percentage: Option<Decimal>,
        /// A setting that changes the stop standing, as the services read it; `false` for a new
        /// stop and for a removal.
        change: bool,
        /// The number of the latest entry that the services read when they found a
        /// stop standing, or none, for a setting or a removal. Another entry since then, and the
        /// command is refused as `Changed`, so that the services read again under no stale view.
        read_up_to: Option<i32>,
    },
}

impl PortfolioCommand {
    /// Its name, kept with its command key.
    pub fn code(&self) -> &'static str {
        match self {
            Self::CreateAccount { .. } => "create_bank_account",
            Self::Rename { .. } => "rename_bank_account",
            Self::Record(_) => "record",
            Self::Correct { .. } => "correct",
            Self::Cancel { .. } => "cancel",
            Self::Stop {
                percentage: Some(_),
                ..
            } => "stop",
            Self::Stop { .. } => "stop_removal",
        }
    }
}

/// What a command recorded: the numbers of its entries, or its bank account.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Recorded {
    pub entries: Vec<i32>,
    pub bank_account: Option<Uuid>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PortfolioOutcome {
    Done(Recorded),
    /// The command key came before, from the same member for the same command: what it recorded
    /// then, and nothing more now (E05-REQ-22).
    Repeated(Recorded),
    /// The command key came before from another member or for another command.
    KeyUsed,
    /// Another bank account uses this name now (E05-REQ-03).
    NameTaken,
    UnknownAccount,
    /// No such entry, or a reversal, which is not corrected or cancelled itself.
    UnknownEntry,
    /// Corrected or cancelled already (E05-REQ-20): by whom, when, and whether it was a correction.
    AlreadyReversed {
        by: String,
        at: Timestamp,
        corrected: bool,
    },
    /// A replacement keeps the kind of the entry it replaces.
    KindDiffers,
    /// E05-REQ-32 — the change would leave the quantity of the security in a bank account below
    /// zero at the end of `date`; `held` is what that account held on that day before its sells.
    MoreThanHeld {
        date: Date,
        held: Decimal,
    },
    /// E05-REQ-32, 82 — the same, in one reading of a split that waits, with it or without it,
    /// while the change holds in another: that split, which a member decides first (M3 of the
    /// review of #375).
    MoreThanHeldWhileSplitWaits {
        date: Date,
        held: Decimal,
        split: FeedSplit,
    },
    /// E05-REQ-33 — the change would leave shares of one security in two quote currencies at the
    /// end of `date` (a bank account, or the bank accounts together): one average cost cannot mix
    /// them. The currencies, in alphabetical order.
    CurrenciesMixed {
        date: Date,
        currencies: Vec<String>,
    },
    /// E05-REQ-61 — a dividend would name a security that its bank account did not hold before
    /// its pay date: the dividend recorded or corrected, or one that stands, whose buys a
    /// cancellation or a correction would take away. Its symbol and pay date.
    NotHeld {
        symbol: String,
        date: Date,
    },
    /// E05-REQ-61 — a cancellation or a correction of a buy or an opening holding would take away
    /// the purchase that a standing dividend needs: that dividend's symbol and pay date.
    PurchaseNeeded {
        symbol: String,
        date: Date,
    },
    /// E05-REQ-66 — a withholding refund names an entry that is not a dividend.
    NotADividend,
    /// E05-REQ-66 — a cancellation of a dividend that a standing withholding refund names: that
    /// refund's number. The refund is cancelled first.
    RefundNamesIt {
        number: i32,
    },
    /// E05-REQ-67 — a trailing stop is set only on a security that the bank accounts hold now.
    NotHeldNow,
    /// A stop is changed or removed by a new entry, never corrected or cancelled (INV-4).
    StopNotReversible,
    /// The entries changed since the services read them for a removal of a stop: read again.
    Changed,
    /// E03-REQ-197 — the change makes held a security whose study is archived, and it came
    /// without the member's confirmation: nothing is recorded. The symbols.
    StudyArchived {
        symbols: Vec<String>,
    },
}

/// A name of a bank account, with its author.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BankAccountName {
    pub name: String,
    pub by: String,
    pub at: Timestamp,
}

/// A bank account as the page reads it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BankAccountLine {
    pub id: Uuid,
    pub currency: String,
    /// Oldest first: the last one is in use, the first one gave the account its author.
    pub names: Vec<BankAccountName>,
}

impl BankAccountLine {
    /// The name in use.
    pub fn name(&self) -> &str {
        self.names.last().map_or("", |n| n.name.as_str())
    }
}

/// An entry as the page reads it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PortfolioEntryLine {
    pub id: Uuid,
    pub number: i32,
    /// `deposit`, `withdrawal`, `transfer`, `buy`, `sell`, `opening_holding`, `opening_cash` or
    /// `reversal`.
    pub kind: String,
    pub date: Option<Date>,
    pub account: Option<Uuid>,
    pub amount: Option<Decimal>,
    pub to_account: Option<Uuid>,
    pub to_amount: Option<Decimal>,
    pub member: Option<Uuid>,
    pub author: String,
    pub recorded_at: Timestamp,
    pub reason: Option<String>,
    /// A reversal: the entry it reverses.
    pub reverses: Option<Uuid>,
    /// A replacement: the entry its correction reversed.
    pub replaces: Option<Uuid>,
    /// A trade or an opening holding: its security and what it says.
    pub trade: Option<TradeLine>,
    /// A dividend, a fee or other income: what it says beyond its amount.
    pub income: Option<IncomeLine>,
    /// A trailing stop set, changed or removed: its security and percentage.
    pub stop: Option<StopLine>,
}

/// What a setting or a removal of a trailing stop names (E05-REQ-77).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StopLine {
    pub security: Uuid,
    pub symbol: String,
    pub company: Option<String>,
    /// The percentage set; `None` for a removal.
    pub percentage: Option<Decimal>,
    /// A setting that changed the stop standing when it was recorded, as the member saw it; `false`
    /// for a new stop and for a removal.
    pub change: bool,
}

/// What a dividend, a fee or other income says beyond its date, bank account and amount.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IncomeLine {
    /// A dividend: its security, with its symbol and company, and its facts.
    pub security: Option<Uuid>,
    pub symbol: Option<String>,
    pub company: Option<String>,
    pub currency: Option<String>,
    pub gross: Option<Decimal>,
    pub withheld: Option<Decimal>,
    /// The country that withheld a dividend's tax, or that a refund comes from.
    pub country: Option<String>,
    pub ex_date: Option<Date>,
    pub rate: Option<TradeRate>,
    /// A fee or other income: what it is for.
    pub description: Option<String>,
    /// Other income: a withholding refund, and the dividend it refunds.
    pub refund: bool,
    pub refunds: Option<Uuid>,
}

/// What a buy, a sell or an opening holding says beyond its date and bank account: a trade has a
/// price and fees (its settled amount is the entry's amount), an opening holding its two costs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TradeLine {
    pub security: Uuid,
    pub symbol: String,
    /// The company's name, as the latest profile or the study gives it.
    pub company: Option<String>,
    pub quote_currency: String,
    pub quantity: Decimal,
    /// A buy or a sell.
    pub price: Option<Decimal>,
    pub fees: Option<Decimal>,
    pub rate: Option<TradeRate>,
    /// An opening holding: its total cost in the quote currency and in CHF.
    pub cost: Option<Decimal>,
    pub cost_chf: Option<Decimal>,
}

/// What a confirmed split did to one bank account's holding (E05-REQ-79), with the member who
/// confirmed it and when.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SplitRescaleLine {
    pub account: Uuid,
    pub symbol: String,
    pub quote_currency: String,
    pub split: FeedSplit,
    pub by: String,
    pub at: Timestamp,
    pub quantity_before: Decimal,
    pub quantity_after: Decimal,
    pub average_before: Decimal,
    pub average_after: Decimal,
    pub cost_chf: Decimal,
}

/// A security that a trade may name: one with a stored quote currency (E05-REQ-28).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TradeSecurity {
    pub id: Uuid,
    pub symbol: String,
    pub company: Option<String>,
    pub quote_currency: String,
}

/// One standing trade as the check of the quantities reads it.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Held {
    account: Uuid,
    security: Uuid,
    /// The quote currency of the trade.
    currency: String,
    date: Date,
    /// Signed: a buy adds, a sell takes.
    quantity: Decimal,
}

/// How many units a share of a security counts on a day, through the splits of the reading at
/// hand; `None` when out of range.
type PerShare<'a> = &'a dyn Fn(Uuid, Date) -> Option<Decimal>;

/// PURE: a quantity in units on the shares of its day, to 6 decimals toward zero
/// ([`shares_of`]): a remainder smaller than 0.000001 share is zero. Out of range, as it is.
fn day_shares(units: Decimal, per_share: Option<Decimal>) -> Decimal {
    per_share.and_then(|p| shares_of(units, p)).unwrap_or(units)
}

/// A day that ends below zero (E05-REQ-32).
#[derive(Debug, Clone, PartialEq, Eq)]
struct Short {
    account: Uuid,
    security: Uuid,
    date: Date,
    /// What the account held on that day before its sells, the day's buys included, on the shares
    /// of that day.
    available: Decimal,
    /// What it holds at the end of that day, below zero, on the shares of that day.
    left: Decimal,
}

/// PURE (E05-REQ-32): the first day at whose end a security's quantity in a bank account is below
/// zero; none when every day ends at zero or more. The entries of one day count together. The
/// quantities are in units, each day read on its shares through `per_share`, so that a remainder
/// smaller than 0.000001 share counts as zero (lead decision 2026-12-23).
fn shortfall(trades: &[Held], per_share: PerShare<'_>) -> Option<Short> {
    let mut days: BTreeMap<(Uuid, Uuid), BTreeMap<Date, (Decimal, Decimal)>> = BTreeMap::new();
    for t in trades {
        let day = days
            .entry((t.account, t.security))
            .or_default()
            .entry(t.date)
            .or_default();
        if t.quantity > Decimal::ZERO {
            day.0 += t.quantity;
        } else {
            day.1 -= t.quantity;
        }
    }
    let mut first: Option<Short> = None;
    for ((account, security), by_day) in &days {
        let mut held = Decimal::ZERO;
        for (date, (bought, sold)) in by_day {
            let available = held + bought;
            held = available - sold;
            // An oversell smaller than 0.000001 share reads as none here, as everywhere (m2 of the
            // counter-review of #375): a confirmation re-checks every account with the splits in
            // use after it, so no decision leaves a day below zero.
            let unit = per_share(*security, *date);
            let left = day_shares(held, unit);
            if left < Decimal::ZERO {
                if first.as_ref().is_none_or(|f| *date < f.date) {
                    first = Some(Short {
                        account: *account,
                        security: *security,
                        date: *date,
                        available: day_shares(available, unit).normalize(),
                        left: left.normalize(),
                    });
                }
                break;
            }
        }
    }
    first
}

/// PURE (E05-REQ-33): the first day at whose end shares of one security are held in two quote
/// currencies, in one bank account or in the bank accounts together, with those currencies; none
/// when each day ends with one currency at most. A bank account that sold, in one currency, shares
/// it held in another holds both, one below zero.
fn currencies_mixed(trades: &[Held], per_share: PerShare<'_>) -> Option<(Date, Vec<String>)> {
    let mut days: BTreeMap<Uuid, BTreeMap<Date, Vec<&Held>>> = BTreeMap::new();
    for t in trades {
        days.entry(t.security)
            .or_default()
            .entry(t.date)
            .or_default()
            .push(t);
    }
    let mut first: Option<(Date, Vec<String>)> = None;
    for (security, by_day) in &days {
        // In units, with the day of the latest entry of each account and currency.
        let mut held: BTreeMap<(Uuid, &str), (Decimal, Date)> = BTreeMap::new();
        for (date, day) in by_day {
            for t in day {
                let q = held
                    .entry((t.account, t.currency.as_str()))
                    .or_insert((Decimal::ZERO, *date));
                *q = (q.0 + t.quantity, *date);
            }
            let mut together: BTreeMap<&str, Decimal> = BTreeMap::new();
            let mut by_account: BTreeMap<Uuid, BTreeSet<&str>> = BTreeMap::new();
            for ((account, currency), (units, last)) in &held {
                // A remainder smaller than 0.000001 share is none ([`none_left`]).
                let bases = [per_share(*security, *last), per_share(*security, *date)];
                if !none_left(*units, &bases) {
                    let q = &day_shares(*units, bases[1]);
                    by_account.entry(*account).or_default().insert(currency);
                    *together.entry(currency).or_default() += q;
                }
            }
            let mixed = by_account
                .values()
                .find(|c| c.len() > 1)
                .map(|c| c.iter().map(|c| (*c).to_string()).collect::<Vec<_>>())
                .or_else(|| {
                    let positive: Vec<String> = together
                        .iter()
                        .filter(|(_, q)| **q > Decimal::ZERO)
                        .map(|(c, _)| (*c).to_string())
                        .collect();
                    (positive.len() > 1).then_some(positive)
                });
            if let Some(currencies) = mixed {
                if first.as_ref().is_none_or(|(d, _)| date < d) {
                    first = Some((*date, currencies));
                }
                break;
            }
        }
    }
    first
}

pub(crate) async fn lock(db: &mut PgConnection) -> Result<(), sqlx::Error> {
    sqlx::query("SELECT pg_advisory_xact_lock($1)")
        .bind(LOCK_PORTFOLIO)
        .execute(db)
        .await?;
    Ok(())
}

/// What a command key recorded, if it came before: `Err(())` when from another member or for
/// another command.
async fn earlier(
    db: &mut PgConnection,
    key: Uuid,
    member: Uuid,
    command: &str,
) -> Result<Option<Result<Recorded, ()>>, sqlx::Error> {
    let row = sqlx::query(
        "SELECT member_id, command, entry_numbers, bank_account_id FROM portfolio_commands \
         WHERE key = $1",
    )
    .bind(key)
    .fetch_optional(db)
    .await?;
    let Some(row) = row else {
        return Ok(None);
    };
    let by: Uuid = row.try_get("member_id")?;
    let done: String = row.try_get("command")?;
    if by != member || done != command {
        return Ok(Some(Err(())));
    }
    Ok(Some(Ok(Recorded {
        entries: row.try_get("entry_numbers")?,
        bank_account: row.try_get("bank_account_id")?,
    })))
}

/// Whether another bank account than `own` uses this name now.
async fn name_taken(
    db: &mut PgConnection,
    name_key: &str,
    own: Option<Uuid>,
) -> Result<bool, sqlx::Error> {
    sqlx::query_scalar(
        "SELECT EXISTS (SELECT FROM (SELECT DISTINCT ON (bank_account_id) bank_account_id, name_key \
           FROM bank_account_names ORDER BY bank_account_id, named_at DESC, id DESC) n \
         WHERE n.name_key = $1 AND ($2::uuid IS NULL OR n.bank_account_id <> $2))",
    )
    .bind(name_key)
    .bind(own)
    .fetch_one(db)
    .await
}

async fn account_exists(db: &mut PgConnection, account: Uuid) -> Result<bool, sqlx::Error> {
    sqlx::query_scalar("SELECT EXISTS (SELECT FROM bank_accounts WHERE id = $1)")
        .bind(account)
        .fetch_one(db)
        .await
}

async fn add_name(
    db: &mut PgConnection,
    account: Uuid,
    name: &str,
    name_key: &str,
    author: Uuid,
    now: Timestamp,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "INSERT INTO bank_account_names (id, bank_account_id, name, name_key, named_by, named_at) \
         VALUES ($1, $2, $3, $4, $5, $6)",
    )
    .bind(Uuid::now_v7())
    .bind(account)
    .bind(name)
    .bind(name_key)
    .bind(author)
    .bind(now.to_sqlx())
    .execute(db)
    .await?;
    Ok(())
}

/// Whether an entry of this kind sets, changes or removes a trailing stop.
fn is_stop(kind: &str) -> bool {
    matches!(kind, "stop" | "stop_removal")
}

/// The number of the latest entry, 0 before the first.
pub(crate) async fn latest_number(db: &mut PgConnection) -> Result<i32, sqlx::Error> {
    sqlx::query_scalar("SELECT coalesce(max(number), 0) FROM portfolio_entries")
        .fetch_one(db)
        .await
}

/// The standing trades and opening holdings of the securities `securities`, all of them for
/// `None`, as the checks of the quantities read them, with the id of each entry.
async fn standing_held(
    db: &mut PgConnection,
    securities: Option<&[Uuid]>,
) -> Result<Vec<(Uuid, Held)>, sqlx::Error> {
    let rows = sqlx::query(
        "SELECT e.id, e.kind, e.bank_account_id, e.security_id, e.quote_currency, e.entry_date, \
         e.quantity \
         FROM portfolio_entries e WHERE e.kind IN ('buy', 'sell', 'opening_holding') \
         AND ($1::uuid[] IS NULL OR e.security_id = ANY($1)) \
         AND NOT EXISTS (SELECT FROM portfolio_entries r WHERE r.reverses = e.id)",
    )
    .bind(securities)
    .fetch_all(&mut *db)
    .await?;
    let mut found = Vec::with_capacity(rows.len());
    for r in &rows {
        let kind: String = r.try_get("kind")?;
        let date: jiff_sqlx::Date = r.try_get("entry_date")?;
        let quantity: Decimal = r.try_get("quantity")?;
        found.push((
            r.try_get("id")?,
            Held {
                account: r.try_get("bank_account_id")?,
                security: r.try_get("security_id")?,
                currency: r.try_get("quote_currency")?,
                date: date.to_jiff(),
                quantity: if kind == "sell" { -quantity } else { quantity },
            },
        ));
    }
    Ok(found)
}

/// The splits of each security in one reading, oldest first.
type SplitsBySecurity = HashMap<Uuid, Vec<FeedSplit>>;

/// The splits in use of each security, oldest first (E05-REQ-84).
async fn splits_of(
    db: &mut PgConnection,
    securities: impl IntoIterator<Item = Uuid>,
    now: Timestamp,
) -> Result<HashMap<Uuid, Vec<FeedSplit>>, sqlx::Error> {
    let mut found = HashMap::new();
    for security in securities {
        let splits = crate::splits::accepted_splits(db, security, now).await?;
        found.insert(security, splits);
    }
    Ok(found)
}

/// PURE (E05-REQ-78, 84): each quantity in units of the splits in use of its security
/// ([`units_per_share`]), so that the quantities of a security dated on both sides of a split add
/// on one basis of shares. A quantity whose units do not fit stays as typed; the checks of an entry
/// keep the values far below that range.
fn in_units(trades: &mut [Held], splits: &HashMap<Uuid, Vec<FeedSplit>>) {
    for t in trades {
        let units = splits
            .get(&t.security)
            .and_then(|s| units_per_share(s, Some(t.date)));
        if let Some(q) = units.and_then(|u| t.quantity.checked_mul(u)) {
            t.quantity = q;
        }
    }
}

/// E05-REQ-67 — whether the bank accounts together hold some of the security now: its standing
/// buys and opening holdings less its standing sells, on the shares of now through the splits in
/// use (buy 10, split 2:1, sell 15 holds 5), at least 0.000001 share (lead decision 2026-12-23).
/// Read under the lock.
pub(crate) async fn held_now(
    db: &mut PgConnection,
    security: Uuid,
    now: Timestamp,
) -> Result<bool, sqlx::Error> {
    let mut trades: Vec<Held> = standing_held(db, Some(&[security]))
        .await?
        .into_iter()
        .map(|(_, h)| h)
        .collect();
    let splits = splits_of(db, [security], now).await?;
    in_units(&mut trades, &splits);
    let in_use = splits.get(&security).map_or(&[][..], Vec::as_slice);
    Ok(held_by_an_account(&trades, in_use))
}

/// PURE (E05-REQ-67; review of #375): whether a bank account holds some of one security now: its
/// quantity in units, read on the shares of the day of its latest entry and on those of now, is not
/// none ([`none_left`]). Per bank account: two accounts with 0.0000006 share each hold none.
fn held_by_an_account(trades: &[Held], in_use: &[FeedSplit]) -> bool {
    let mut by_account: BTreeMap<Uuid, (Decimal, Date)> = BTreeMap::new();
    for t in trades {
        let q = by_account
            .entry(t.account)
            .or_insert((Decimal::ZERO, t.date));
        *q = (q.0.saturating_add(t.quantity), q.1.max(t.date));
    }
    let now = units_per_share(in_use, None);
    by_account.values().any(|(units, last)| {
        *units > Decimal::ZERO && !none_left(*units, &[units_per_share(in_use, Some(*last)), now])
    })
}

/// A bank account that a confirmation would leave below zero (lead decision 2026-12-23).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct LeftBelowZero {
    pub account: String,
    pub date: Date,
    /// What the account would hold at the end of that day, on the shares of that day.
    pub left: Decimal,
}

/// E05-REQ-32, 79 — the first bank account and day whose quantity of `security` would end below
/// zero through the splits in use `splits`, as a confirmation would leave them; none when every
/// day holds. An entry recorded before a split reached the feed was checked without it. Read under
/// the lock of the portfolio.
pub(crate) async fn below_zero_with(
    db: &mut PgConnection,
    security: Uuid,
    splits: &[FeedSplit],
) -> Result<Option<LeftBelowZero>, sqlx::Error> {
    let mut trades: Vec<Held> = standing_held(db, Some(&[security]))
        .await?
        .into_iter()
        .map(|(_, h)| h)
        .collect();
    let reading = HashMap::from([(security, splits.to_vec())]);
    in_units(&mut trades, &reading);
    let per_share = |_: Uuid, date: Date| units_per_share(splits, Some(date));
    let Some(short) = shortfall(&trades, &per_share) else {
        return Ok(None);
    };
    let account: Option<String> = sqlx::query_scalar(
        "SELECT name FROM bank_account_names WHERE bank_account_id = $1 \
         ORDER BY named_at DESC, id DESC LIMIT 1",
    )
    .bind(short.account)
    .fetch_optional(&mut *db)
    .await?;
    Ok(Some(LeftBelowZero {
        account: account.unwrap_or_default(),
        date: short.date,
        left: short.left,
    }))
}

/// Record whether the portfolio holds each of the securities now, where that changed (the view
/// `held_securities` reads the latest record): after an entry that moves a quantity and after a
/// confirmed split, under the lock of the portfolio, in the transaction that writes.
pub(crate) async fn note_held(
    db: &mut PgConnection,
    securities: &[Uuid],
    now: Timestamp,
) -> Result<(), sqlx::Error> {
    for security in securities {
        let held = held_now(db, *security, now).await?;
        let was: Option<bool> = sqlx::query_scalar(
            "SELECT held FROM portfolio_held WHERE security_id = $1 ORDER BY id DESC LIMIT 1",
        )
        .bind(security)
        .fetch_optional(&mut *db)
        .await?;
        if was.unwrap_or(false) == held {
            continue;
        }
        sqlx::query(
            "INSERT INTO portfolio_held (id, security_id, held, recorded_at) \
             VALUES ($1, $2, $3, $4)",
        )
        .bind(Uuid::now_v7())
        .bind(security)
        .bind(held)
        .bind(now.to_sqlx())
        .execute(&mut *db)
        .await?;
    }
    Ok(())
}

/// E05-REQ-67, 71, 72 — a setting, change or removal of a trailing stop; its number.
async fn add_stop(
    db: &mut PgConnection,
    security: Uuid,
    date: Date,
    percentage: Option<Decimal>,
    change: bool,
    author: Uuid,
    now: Timestamp,
) -> Result<i32, sqlx::Error> {
    let number = next_number(db).await?;
    sqlx::query(
        "INSERT INTO portfolio_entries (id, number, kind, entry_date, security_id, \
         stop_percentage, stop_change, author_id, recorded_at) \
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9)",
    )
    .bind(Uuid::now_v7())
    .bind(number)
    .bind(if percentage.is_some() {
        "stop"
    } else {
        "stop_removal"
    })
    .bind(date.to_sqlx())
    .bind(security)
    .bind(percentage)
    .bind(percentage.map(|_| change))
    .bind(author)
    .bind(now.to_sqlx())
    .execute(db)
    .await?;
    Ok(number)
}

async fn next_number(db: &mut PgConnection) -> Result<i32, sqlx::Error> {
    sqlx::query_scalar("SELECT coalesce(max(number), 0) + 1 FROM portfolio_entries")
        .fetch_one(db)
        .await
}

/// Add an entry, or a replacement of `replaces`; its number.
async fn add_entry(
    db: &mut PgConnection,
    entry: &PortfolioEntry,
    replaces: Option<Uuid>,
    author: Uuid,
    now: Timestamp,
) -> Result<i32, sqlx::Error> {
    match entry {
        PortfolioEntry::Cash(cash) => add_cash(db, cash, replaces, author, now).await,
        PortfolioEntry::Trade(trade) => add_trade(db, trade, replaces, author, now).await,
        PortfolioEntry::Opening(opening) => add_opening(db, opening, replaces, author, now).await,
        PortfolioEntry::Income(income) => add_income(db, income, replaces, author, now).await,
    }
}

async fn add_income(
    db: &mut PgConnection,
    income: &IncomeEntry,
    replaces: Option<Uuid>,
    author: Uuid,
    now: Timestamp,
) -> Result<i32, sqlx::Error> {
    let number = next_number(db).await?;
    let dividend = income.dividend.as_ref();
    let country = dividend
        .map(|d| d.country.clone())
        .or_else(|| income.refund.as_ref().map(|r| r.country.clone()));
    let refund = match income.kind {
        IncomeKind::OtherIncome => Some(income.refund.is_some()),
        _ => None,
    };
    sqlx::query(
        "INSERT INTO portfolio_entries (id, number, kind, entry_date, bank_account_id, amount, \
         security_id, rate_chf, rate_session, rate_typed, dividend_currency, gross, withheld, \
         tax_country, ex_date, description, refund, refunds, replaces, author_id, recorded_at) \
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14, $15, $16, $17, \
         $18, $19, $20, $21)",
    )
    .bind(Uuid::now_v7())
    .bind(number)
    .bind(income.kind.code())
    .bind(income.date.to_sqlx())
    .bind(income.account)
    .bind(income.amount)
    .bind(dividend.map(|d| d.security))
    .bind(income.rate.map(|r| r.rate))
    .bind(income.rate.and_then(|r| r.session).map(|d| d.to_sqlx()))
    .bind(income.rate.map(|r| r.session.is_none()))
    .bind(dividend.map(|d| d.currency.clone()))
    .bind(dividend.map(|d| d.gross))
    .bind(dividend.map(|d| d.withheld))
    .bind(country)
    .bind(dividend.and_then(|d| d.ex_date).map(|d| d.to_sqlx()))
    .bind(&income.description)
    .bind(refund)
    .bind(income.refund.as_ref().and_then(|r| r.dividend))
    .bind(replaces)
    .bind(author)
    .bind(now.to_sqlx())
    .execute(db)
    .await?;
    Ok(number)
}

/// E05-REQ-60, 61 — whether every dividend that stands once `reversed` no longer counts and `added`
/// does names a security that its bank account held before its pay date: a buy or an opening
/// holding of it in that account, dated earlier, that stands. Read under the lock of the
/// portfolio, in the transaction that writes. A sell later does not matter (E05-REQ-60).
async fn dividends_held(
    db: &mut PgConnection,
    reversed: Option<Uuid>,
    added: Option<&PortfolioEntry>,
) -> Result<Option<PortfolioOutcome>, sqlx::Error> {
    let rows = sqlx::query(
        "SELECT e.id, e.kind, e.bank_account_id, e.security_id, e.entry_date, s.symbol \
         FROM portfolio_entries e JOIN securities s ON s.id = e.security_id \
         WHERE e.kind IN ('buy', 'opening_holding', 'dividend') \
         AND NOT EXISTS (SELECT FROM portfolio_entries r WHERE r.reverses = e.id)",
    )
    .fetch_all(&mut *db)
    .await?;
    // The earliest standing purchase of each security in each bank account.
    let mut first: HashMap<(Uuid, Uuid), Date> = HashMap::new();
    let mut dividends: Vec<(Uuid, Uuid, Date, String)> = Vec::new();
    let mut symbols: HashMap<Uuid, String> = HashMap::new();
    for r in &rows {
        let id: Uuid = r.try_get("id")?;
        let kind: String = r.try_get("kind")?;
        let account: Uuid = r.try_get("bank_account_id")?;
        let security: Uuid = r.try_get("security_id")?;
        let date: jiff_sqlx::Date = r.try_get("entry_date")?;
        let symbol: String = r.try_get("symbol")?;
        symbols.insert(security, symbol.clone());
        if Some(id) == reversed {
            continue;
        }
        if kind == "dividend" {
            dividends.push((account, security, date.to_jiff(), symbol));
        } else {
            let day = first.entry((account, security)).or_insert(date.to_jiff());
            *day = (*day).min(date.to_jiff());
        }
    }
    match added {
        Some(PortfolioEntry::Income(IncomeEntry {
            date,
            account,
            dividend: Some(d),
            ..
        })) => {
            let symbol: String = match symbols.get(&d.security) {
                Some(symbol) => symbol.clone(),
                None => {
                    sqlx::query_scalar("SELECT symbol FROM securities WHERE id = $1")
                        .bind(d.security)
                        .fetch_one(&mut *db)
                        .await?
                }
            };
            dividends.push((*account, d.security, *date, symbol));
        }
        Some(PortfolioEntry::Trade(t)) if t.kind == TradeKind::Buy => {
            let day = first.entry((t.account, t.security)).or_insert(t.date);
            *day = (*day).min(t.date);
        }
        Some(PortfolioEntry::Opening(o)) => {
            let day = first.entry((o.account, o.security)).or_insert(o.date);
            *day = (*day).min(o.date);
        }
        _ => {}
    }
    dividends.sort_by_key(|(_, _, date, _)| *date);
    Ok(dividends
        .into_iter()
        .find(|(account, security, date, _)| {
            first
                .get(&(*account, *security))
                .is_none_or(|bought| bought >= date)
        })
        .map(|(_, _, date, symbol)| PortfolioOutcome::NotHeld { symbol, date }))
}

/// E05-REQ-66 — whether the entry that a withholding refund names is a dividend that stands.
async fn refunds_a_dividend(
    db: &mut PgConnection,
    entry: &PortfolioEntry,
) -> Result<bool, sqlx::Error> {
    let PortfolioEntry::Income(IncomeEntry {
        refund: Some(Refund {
            dividend: Some(dividend),
            ..
        }),
        ..
    }) = entry
    else {
        return Ok(true);
    };
    sqlx::query_scalar(
        "SELECT EXISTS (SELECT FROM portfolio_entries WHERE id = $1 AND kind = 'dividend' \
         AND NOT EXISTS (SELECT FROM portfolio_entries r WHERE r.reverses = $1))",
    )
    .bind(dividend)
    .fetch_one(db)
    .await
}

/// A dividend left without the purchase it needs, said as the refusal of the change of that
/// purchase (E05-REQ-61).
fn purchase_needed(why: PortfolioOutcome) -> PortfolioOutcome {
    match why {
        PortfolioOutcome::NotHeld { symbol, date } => {
            PortfolioOutcome::PurchaseNeeded { symbol, date }
        }
        other => other,
    }
}

/// The number of a standing withholding refund that names this dividend, if one does. A refund
/// names the first entry of a dividend, and follows its corrections: the whole chain is read.
async fn refund_naming(db: &mut PgConnection, dividend: Uuid) -> Result<Option<i32>, sqlx::Error> {
    sqlx::query_scalar(
        "WITH RECURSIVE chain(id, replaces) AS ( \
           SELECT id, replaces FROM portfolio_entries WHERE id = $1 \
           UNION ALL \
           SELECT p.id, p.replaces FROM portfolio_entries p JOIN chain c ON p.id = c.replaces) \
         SELECT e.number FROM portfolio_entries e WHERE e.refunds IN (SELECT id FROM chain) \
         AND NOT EXISTS (SELECT FROM portfolio_entries r WHERE r.reverses = e.id) \
         ORDER BY e.number LIMIT 1",
    )
    .bind(dividend)
    .fetch_optional(db)
    .await
}

/// Whether a change of this kind can leave a dividend without the purchase it needs.
fn touches_dividends(kind: &str) -> bool {
    matches!(kind, "buy" | "opening_holding" | "dividend")
}

async fn add_opening(
    db: &mut PgConnection,
    opening: &OpeningHolding,
    replaces: Option<Uuid>,
    author: Uuid,
    now: Timestamp,
) -> Result<i32, sqlx::Error> {
    let number = next_number(db).await?;
    sqlx::query(
        "INSERT INTO portfolio_entries (id, number, kind, entry_date, bank_account_id, \
         security_id, quote_currency, quantity, cost, cost_chf, replaces, author_id, recorded_at) \
         VALUES ($1, $2, 'opening_holding', $3, $4, $5, $6, $7, $8, $9, $10, $11, $12)",
    )
    .bind(Uuid::now_v7())
    .bind(number)
    .bind(opening.date.to_sqlx())
    .bind(opening.account)
    .bind(opening.security)
    .bind(&opening.quote_currency)
    .bind(opening.quantity)
    .bind(opening.cost)
    .bind(opening.cost_chf)
    .bind(replaces)
    .bind(author)
    .bind(now.to_sqlx())
    .execute(db)
    .await?;
    Ok(number)
}

async fn add_trade(
    db: &mut PgConnection,
    trade: &TradeEntry,
    replaces: Option<Uuid>,
    author: Uuid,
    now: Timestamp,
) -> Result<i32, sqlx::Error> {
    let number = next_number(db).await?;
    sqlx::query(
        "INSERT INTO portfolio_entries (id, number, kind, entry_date, bank_account_id, amount, \
         security_id, quote_currency, quantity, price, fees, rate_chf, rate_session, rate_typed, \
         replaces, author_id, recorded_at) \
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14, $15, $16, $17)",
    )
    .bind(Uuid::now_v7())
    .bind(number)
    .bind(trade.kind.code())
    .bind(trade.date.to_sqlx())
    .bind(trade.account)
    .bind(trade.amount)
    .bind(trade.security)
    .bind(&trade.quote_currency)
    .bind(trade.quantity)
    .bind(trade.price)
    .bind(trade.fees)
    .bind(trade.rate.map(|r| r.rate))
    .bind(trade.rate.and_then(|r| r.session).map(|d| d.to_sqlx()))
    .bind(trade.rate.map(|r| r.session.is_none()))
    .bind(replaces)
    .bind(author)
    .bind(now.to_sqlx())
    .execute(db)
    .await?;
    Ok(number)
}

async fn add_cash(
    db: &mut PgConnection,
    entry: &CashEntry,
    replaces: Option<Uuid>,
    author: Uuid,
    now: Timestamp,
) -> Result<i32, sqlx::Error> {
    let number = next_number(db).await?;
    sqlx::query(
        "INSERT INTO portfolio_entries (id, number, kind, entry_date, bank_account_id, amount, \
         to_bank_account_id, to_amount, member_id, replaces, author_id, recorded_at) \
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12)",
    )
    .bind(Uuid::now_v7())
    .bind(number)
    .bind(entry.kind.code())
    .bind(entry.date.to_sqlx())
    .bind(entry.account)
    .bind(entry.amount)
    .bind(entry.to_account)
    .bind(entry.to_amount)
    .bind(entry.member)
    .bind(replaces)
    .bind(author)
    .bind(now.to_sqlx())
    .execute(db)
    .await?;
    Ok(number)
}

async fn add_reversal(
    db: &mut PgConnection,
    entry: Uuid,
    reason: &str,
    author: Uuid,
    now: Timestamp,
) -> Result<i32, sqlx::Error> {
    let number = next_number(db).await?;
    sqlx::query(
        "INSERT INTO portfolio_entries (id, number, kind, reverses, reason, author_id, recorded_at) \
         VALUES ($1, $2, 'reversal', $3, $4, $5, $6)",
    )
    .bind(Uuid::now_v7())
    .bind(number)
    .bind(entry)
    .bind(reason)
    .bind(author)
    .bind(now.to_sqlx())
    .execute(db)
    .await?;
    Ok(number)
}

/// Whether an entry can be reversed now: its kind, or why not.
async fn reversible(
    db: &mut PgConnection,
    entry: Uuid,
) -> Result<Result<String, PortfolioOutcome>, sqlx::Error> {
    let kind: Option<String> =
        sqlx::query_scalar("SELECT kind FROM portfolio_entries WHERE id = $1")
            .bind(entry)
            .fetch_optional(&mut *db)
            .await?;
    let Some(kind) = kind.filter(|k| k != "reversal") else {
        return Ok(Err(PortfolioOutcome::UnknownEntry));
    };
    if is_stop(&kind) {
        return Ok(Err(PortfolioOutcome::StopNotReversible));
    }
    let first = sqlx::query(
        "SELECT m.name, r.recorded_at, \
         EXISTS (SELECT FROM portfolio_entries x WHERE x.replaces = r.reverses) AS corrected \
         FROM portfolio_entries r JOIN members m ON m.id = r.author_id WHERE r.reverses = $1",
    )
    .bind(entry)
    .fetch_optional(&mut *db)
    .await?;
    if let Some(first) = first {
        let at: jiff_sqlx::Timestamp = first.try_get("recorded_at")?;
        return Ok(Err(PortfolioOutcome::AlreadyReversed {
            by: first.try_get("name")?,
            at: at.to_jiff(),
            corrected: first.try_get("corrected")?,
        }));
    }
    Ok(Ok(kind))
}

/// The bank accounts that an entry names exist.
async fn accounts_exist(
    db: &mut PgConnection,
    entry: &PortfolioEntry,
) -> Result<bool, sqlx::Error> {
    let (account, to) = match entry {
        PortfolioEntry::Cash(c) => (c.account, c.to_account),
        PortfolioEntry::Trade(t) => (t.account, None),
        PortfolioEntry::Opening(o) => (o.account, None),
        PortfolioEntry::Income(i) => (i.account, None),
    };
    if !account_exists(db, account).await? {
        return Ok(false);
    }
    match to {
        Some(to) => account_exists(db, to).await,
        None => Ok(true),
    }
}

/// E05-REQ-32, 33, 84 — whether the quantities stay at zero or more on every day once `reversed`
/// no longer counts and `added` does, and the shares of each security in one quote currency at the
/// end of every day; read under the lock of the portfolio, in the transaction that writes. An
/// opening holding adds its shares as a buy does. Each quantity counts on one basis of shares
/// through the splits in use, so that a sale after a split takes new shares (buy 10, split 2:1,
/// sell 20); a refusal gives what was held on the shares of its day.
async fn quantities_hold(
    db: &mut PgConnection,
    reversed: Option<Uuid>,
    added: Option<Held>,
    now: Timestamp,
) -> Result<Option<PortfolioOutcome>, sqlx::Error> {
    let rows = standing_held(db, None).await?;
    let mut trades = Vec::with_capacity(rows.len() + 1);
    let mut touched: HashSet<(Uuid, Uuid)> = HashSet::new();
    let mut securities: HashSet<Uuid> = HashSet::new();
    for (id, held) in rows {
        if Some(id) == reversed {
            touched.insert((held.account, held.security));
            securities.insert(held.security);
            continue;
        }
        trades.push(held);
    }
    if let Some(held) = added {
        touched.insert((held.account, held.security));
        securities.insert(held.security);
        trades.push(held);
    }
    // Only the securities that the change touches: the others are as they were.
    trades.retain(|t| securities.contains(&t.security));
    let splits = splits_of(db, securities.iter().copied(), now).await?;
    // While a split waits, the quantities hold in every reading: without it, and with each
    // decision a member may take on the splits that wait, one at a time and all together, as
    // `judge` reads them (a corrected ratio or a moved date replaces the entry in use). An entry
    // after its day may be on the new shares, as the trade form says (E05-REQ-82), and no
    // decision may leave a day below zero.
    let mut readings: Vec<(SplitsBySecurity, Option<FeedSplit>)> = vec![(splits.clone(), None)];
    for security in &securities {
        for reading in crate::splits::waiting_readings(db, *security, now).await? {
            if splits.get(security) == Some(&reading.splits) {
                continue;
            }
            let mut other = splits.clone();
            other.insert(*security, reading.splits);
            readings.push((other, Some(reading.waiting)));
        }
    }
    let mut refused: Option<(Date, Decimal, Option<FeedSplit>)> = None;
    // A reading that holds, and the split it decides, if any.
    let mut holds: Option<Option<FeedSplit>> = None;
    for (splits, waiting) in &readings {
        let mut read = trades.clone();
        in_units(&mut read, splits);
        let per_share = |security: Uuid, date: Date| {
            splits
                .get(&security)
                .map_or(Some(Decimal::ONE), |s| units_per_share(s, Some(date)))
        };
        if let Some((date, currencies)) = currencies_mixed(&read, &per_share) {
            return Ok(Some(PortfolioOutcome::CurrenciesMixed { date, currencies }));
        }
        read.retain(|t| touched.contains(&(t.account, t.security)));
        // Back from units to the shares of that day, as the member types an entry of that day.
        match shortfall(&read, &per_share) {
            Some(short) if refused.is_none() => {
                refused = Some((short.date, short.available, waiting.clone()));
            }
            Some(_) => {}
            None => {
                if holds.as_ref().is_none_or(Option::is_none) {
                    holds = Some(waiting.clone());
                }
            }
        }
    }
    Ok(refused.map(|(date, held, waiting)| {
        // Refused in every reading: more than held, whatever a member decides. Else the split
        // of the reading that refuses it, or of the one that holds.
        let named = holds.map(|passing| waiting.or(passing));
        match named.flatten() {
            Some(split) => PortfolioOutcome::MoreThanHeldWhileSplitWaits { date, held, split },
            None => PortfolioOutcome::MoreThanHeld { date, held },
        }
    }))
}

impl Store {
    /// What a command key recorded, if it came before (E05-REQ-22): `Some(Err(()))` when another
    /// member or another command sent it. Read before the checks, so that a request sent again is
    /// answered as the first even if a check would now fail.
    pub async fn portfolio_command_done(
        &self,
        key: Uuid,
        member: Uuid,
        command: &str,
    ) -> Result<Option<Result<Recorded, ()>>, StoreError> {
        // Under the lock: a request sent again while the first is still being written waits for
        // it, and gets its answer rather than the checks of the moment (E05-REQ-22).
        let mut tx = self.pool.begin().await?;
        lock(&mut tx).await?;
        let done = earlier(&mut tx, key, member, command).await?;
        tx.commit().await?;
        Ok(done)
    }

    /// Record a change of the portfolio with its command key, in one transaction under the lock of
    /// the portfolio (AD-9): a correction adds its reversal and its replacement together, or
    /// neither. A change that makes held a security whose study is archived — a buy, an opening
    /// holding, or a correction or cancellation that brings shares back (owner default Q-D) — needs
    /// `confirm_archived` (E03-REQ-197), and brings the study back in the same transaction, with
    /// the author and the entry (E03-REQ-198).
    pub async fn portfolio_command(
        &self,
        key: Uuid,
        author: Uuid,
        command: &PortfolioCommand,
        confirm_archived: bool,
        now: Timestamp,
    ) -> Result<PortfolioOutcome, StoreError> {
        let mut tx = self.pool.begin().await?;
        lock(&mut tx).await?;
        match earlier(&mut tx, key, author, command.code()).await? {
            Some(Ok(recorded)) => return Ok(PortfolioOutcome::Repeated(recorded)),
            Some(Err(())) => return Ok(PortfolioOutcome::KeyUsed),
            None => {}
        }
        let recorded = match command {
            PortfolioCommand::CreateAccount {
                name,
                name_key,
                currency,
            } => {
                if name_taken(&mut tx, name_key, None).await? {
                    return Ok(PortfolioOutcome::NameTaken);
                }
                let id = Uuid::now_v7();
                sqlx::query(
                    "INSERT INTO bank_accounts (id, currency, created_by, created_at) \
                     VALUES ($1, $2, $3, $4)",
                )
                .bind(id)
                .bind(currency)
                .bind(author)
                .bind(now.to_sqlx())
                .execute(&mut *tx)
                .await?;
                add_name(&mut tx, id, name, name_key, author, now).await?;
                Recorded {
                    entries: vec![],
                    bank_account: Some(id),
                }
            }
            PortfolioCommand::Rename {
                account,
                name,
                name_key,
            } => {
                if !account_exists(&mut tx, *account).await? {
                    return Ok(PortfolioOutcome::UnknownAccount);
                }
                if name_taken(&mut tx, name_key, Some(*account)).await? {
                    return Ok(PortfolioOutcome::NameTaken);
                }
                let now_name: Option<String> = sqlx::query_scalar(
                    "SELECT name FROM bank_account_names WHERE bank_account_id = $1 \
                     ORDER BY named_at DESC, id DESC LIMIT 1",
                )
                .bind(account)
                .fetch_optional(&mut *tx)
                .await?;
                // The same name again adds nothing.
                if now_name.as_deref() != Some(name.as_str()) {
                    add_name(&mut tx, *account, name, name_key, author, now).await?;
                }
                Recorded {
                    entries: vec![],
                    bank_account: Some(*account),
                }
            }
            PortfolioCommand::Record(entry) => {
                if !accounts_exist(&mut tx, entry).await? {
                    return Ok(PortfolioOutcome::UnknownAccount);
                }
                if let Some(held) = entry.held()
                    && let Some(why) = quantities_hold(&mut tx, None, Some(held), now).await?
                {
                    return Ok(why);
                }
                if !refunds_a_dividend(&mut tx, entry).await? {
                    return Ok(PortfolioOutcome::NotADividend);
                }
                // A purchase added never takes one away: only a dividend recorded is checked.
                if entry.code() == "dividend"
                    && let Some(why) = dividends_held(&mut tx, None, Some(entry)).await?
                {
                    return Ok(why);
                }
                let number = add_entry(&mut tx, entry, None, author, now).await?;
                Recorded {
                    entries: vec![number],
                    bank_account: None,
                }
            }
            PortfolioCommand::Correct {
                entry,
                reason,
                replacement,
            } => {
                let kind = match reversible(&mut tx, *entry).await? {
                    Ok(kind) => kind,
                    Err(why) => return Ok(why),
                };
                if kind != replacement.code() {
                    return Ok(PortfolioOutcome::KindDiffers);
                }
                if !accounts_exist(&mut tx, replacement).await? {
                    return Ok(PortfolioOutcome::UnknownAccount);
                }
                if let Some(held) = replacement.held()
                    && let Some(why) =
                        quantities_hold(&mut tx, Some(*entry), Some(held), now).await?
                {
                    return Ok(why);
                }
                if !refunds_a_dividend(&mut tx, replacement).await? {
                    return Ok(PortfolioOutcome::NotADividend);
                }
                if touches_dividends(&kind)
                    && let Some(why) =
                        dividends_held(&mut tx, Some(*entry), Some(replacement)).await?
                {
                    return Ok(if kind == "dividend" {
                        why
                    } else {
                        purchase_needed(why)
                    });
                }
                let reversal = add_reversal(&mut tx, *entry, reason, author, now).await?;
                let number = add_entry(&mut tx, replacement, Some(*entry), author, now).await?;
                Recorded {
                    entries: vec![reversal, number],
                    bank_account: None,
                }
            }
            PortfolioCommand::Stop {
                security,
                date,
                percentage,
                change,
                read_up_to,
            } => {
                // A removal needs no holding: the services refuse one without a stop standing, as
                // the entries up to `read_up_to` say; any entry added since sends them back.
                if percentage.is_some() && !held_now(&mut tx, *security, now).await? {
                    return Ok(PortfolioOutcome::NotHeldNow);
                }
                if let Some(read) = read_up_to
                    && latest_number(&mut tx).await? != *read
                {
                    return Ok(PortfolioOutcome::Changed);
                }
                let number =
                    add_stop(&mut tx, *security, *date, *percentage, *change, author, now).await?;
                Recorded {
                    entries: vec![number],
                    bank_account: None,
                }
            }
            PortfolioCommand::Cancel { entry, reason } => {
                let kind = match reversible(&mut tx, *entry).await? {
                    Ok(kind) => kind,
                    Err(why) => return Ok(why),
                };
                // Cancelling a buy or an opening holding whose shares were sold later is refused
                // (E05-REQ-32), and so is cancelling one that would leave shares in two quote
                // currencies (E05-REQ-33).
                if matches!(kind.as_str(), "buy" | "sell" | "opening_holding")
                    && let Some(why) = quantities_hold(&mut tx, Some(*entry), None, now).await?
                {
                    return Ok(why);
                }
                // A buy or an opening holding that a standing dividend needs stays (E05-REQ-61).
                if touches_dividends(&kind)
                    && let Some(why) = dividends_held(&mut tx, Some(*entry), None).await?
                {
                    return Ok(purchase_needed(why));
                }
                // A dividend that a standing withholding refund names stays until that refund is
                // cancelled (E05-REQ-66).
                if kind == "dividend"
                    && let Some(number) = refund_naming(&mut tx, *entry).await?
                {
                    return Ok(PortfolioOutcome::RefundNamesIt { number });
                }
                let reversal = add_reversal(&mut tx, *entry, reason, author, now).await?;
                Recorded {
                    entries: vec![reversal],
                    bank_account: None,
                }
            }
        };
        // A stop makes nothing held: the archived studies are not its business.
        if !recorded.entries.is_empty() && !matches!(command, PortfolioCommand::Stop { .. }) {
            // Whether the portfolio holds the securities of these entries, as the view reads it,
            // before the studies made held are looked for. Any entry of a security, a dividend
            // too, records it again: a split that came into use without a member since (a
            // history entry of a first feed) is read then.
            let moved: Vec<Uuid> = sqlx::query_scalar(
                "SELECT DISTINCT coalesce(e.security_id, r.security_id) FROM portfolio_entries e \
                 LEFT JOIN portfolio_entries r ON r.id = e.reverses \
                 WHERE e.number = ANY($1) \
                 AND coalesce(e.security_id, r.security_id) IS NOT NULL",
            )
            .bind(&recorded.entries)
            .fetch_all(&mut *tx)
            .await?;
            note_held(&mut tx, &moved, now).await?;
            // A held security's study is never archived (E03-REQ-188): those found now are made
            // held by this command.
            let bought = crate::archives::held_and_archived(&mut tx, &recorded.entries).await?;
            if !bought.is_empty() {
                if !confirm_archived {
                    let symbols = bought.into_iter().map(|(_, _, symbol)| symbol).collect();
                    return Ok(PortfolioOutcome::StudyArchived { symbols });
                }
                crate::archives::bring_back_bought(
                    &mut tx,
                    &bought,
                    &recorded.entries,
                    author,
                    now,
                )
                .await?;
            }
        }
        sqlx::query(
            "INSERT INTO portfolio_commands \
             (key, member_id, command, entry_numbers, bank_account_id, done_at) \
             VALUES ($1, $2, $3, $4, $5, $6)",
        )
        .bind(key)
        .bind(author)
        .bind(command.code())
        .bind(&recorded.entries)
        .bind(recorded.bank_account)
        .bind(now.to_sqlx())
        .execute(&mut *tx)
        .await?;
        tx.commit().await?;
        Ok(PortfolioOutcome::Done(recorded))
    }

    /// What each confirmed split did to the holdings (E05-REQ-79), in the order of the decisions:
    /// one line for each bank account that held the security on the eve of the split.
    pub async fn split_rescales(&self) -> Result<Vec<SplitRescaleLine>, StoreError> {
        let rows = sqlx::query(
            "SELECT r.bank_account_id, c.symbol, r.quote_currency, s.split_date, s.new_shares, \
             s.old_shares, m.name, d.decided_at, r.quantity_before, r.quantity_after, \
             r.average_before, r.average_after, r.cost_chf \
             FROM portfolio_split_rescales r JOIN split_decisions d ON d.id = r.decision_id \
             JOIN splits s ON s.id = d.split_id JOIN members m ON m.id = d.member_id \
             JOIN securities c ON c.id = r.security_id ORDER BY d.decided_at, d.id, r.id",
        )
        .fetch_all(&self.pool)
        .await?;
        rows.iter()
            .map(|r| {
                let date: jiff_sqlx::Date = r.try_get("split_date")?;
                let at: jiff_sqlx::Timestamp = r.try_get("decided_at")?;
                Ok(SplitRescaleLine {
                    account: r.try_get("bank_account_id")?,
                    symbol: r.try_get("symbol")?,
                    quote_currency: r.try_get("quote_currency")?,
                    split: FeedSplit {
                        date: date.to_jiff(),
                        new_shares: r.try_get("new_shares")?,
                        old_shares: r.try_get("old_shares")?,
                    },
                    by: r.try_get("name")?,
                    at: at.to_jiff(),
                    quantity_before: r.try_get("quantity_before")?,
                    quantity_after: r.try_get("quantity_after")?,
                    average_before: r.try_get("average_before")?,
                    average_after: r.try_get("average_after")?,
                    cost_chf: r.try_get("cost_chf")?,
                })
            })
            .collect::<Result<_, sqlx::Error>>()
            .map_err(StoreError::from)
    }

    /// Every bank account with its names, oldest first, in the order of their first name.
    pub async fn bank_accounts(&self) -> Result<Vec<BankAccountLine>, StoreError> {
        let rows = sqlx::query(
            "SELECT a.id, a.currency, n.name, m.name AS named_by, n.named_at \
             FROM bank_accounts a JOIN bank_account_names n ON n.bank_account_id = a.id \
             JOIN members m ON m.id = n.named_by \
             ORDER BY a.created_at, a.id, n.named_at, n.id",
        )
        .fetch_all(&self.pool)
        .await?;
        let mut accounts: Vec<BankAccountLine> = Vec::new();
        for r in &rows {
            let id: Uuid = r.try_get("id")?;
            let at: jiff_sqlx::Timestamp = r.try_get("named_at")?;
            let name = BankAccountName {
                name: r.try_get("name")?,
                by: r.try_get("named_by")?,
                at: at.to_jiff(),
            };
            match accounts.last_mut() {
                Some(last) if last.id == id => last.names.push(name),
                _ => accounts.push(BankAccountLine {
                    id,
                    currency: r.try_get("currency")?,
                    names: vec![name],
                }),
            }
        }
        Ok(accounts)
    }

    /// Every entry of the portfolio, newest first (E05-REQ-21).
    pub async fn portfolio_entries(&self) -> Result<Vec<PortfolioEntryLine>, StoreError> {
        let rows = sqlx::query(
            "SELECT e.*, m.name AS author, s.symbol, \
             coalesce(p.name, t.company_name) AS company \
             FROM portfolio_entries e JOIN members m ON m.id = e.author_id \
             LEFT JOIN securities s ON s.id = e.security_id \
             LEFT JOIN studies t ON t.security_id = e.security_id \
             LEFT JOIN LATERAL (SELECT name FROM security_profiles x \
               WHERE x.security_id = e.security_id ORDER BY seen_at DESC, id DESC LIMIT 1) p ON true \
             ORDER BY e.number DESC",
        )
        .fetch_all(&self.pool)
        .await?;
        let mut entries = Vec::with_capacity(rows.len());
        for r in &rows {
            let date: Option<jiff_sqlx::Date> = r.try_get("entry_date")?;
            let at: jiff_sqlx::Timestamp = r.try_get("recorded_at")?;
            let security: Option<Uuid> = r.try_get("security_id")?;
            let kind: String = r.try_get("kind")?;
            let session: Option<jiff_sqlx::Date> = r.try_get("rate_session")?;
            let rate: Option<Decimal> = r.try_get("rate_chf")?;
            let rate = rate.map(|rate| TradeRate {
                rate,
                session: session.map(|d| d.to_jiff()),
            });
            let income = match kind.as_str() {
                "dividend" | "fee" | "other_income" => {
                    let ex_date: Option<jiff_sqlx::Date> = r.try_get("ex_date")?;
                    let refund: Option<bool> = r.try_get("refund")?;
                    Some(IncomeLine {
                        security,
                        symbol: r.try_get("symbol")?,
                        company: r.try_get("company")?,
                        currency: r.try_get("dividend_currency")?,
                        gross: r.try_get("gross")?,
                        withheld: r.try_get("withheld")?,
                        country: r.try_get("tax_country")?,
                        ex_date: ex_date.map(|d| d.to_jiff()),
                        rate,
                        description: r.try_get("description")?,
                        refund: refund.unwrap_or(false),
                        refunds: r.try_get("refunds")?,
                    })
                }
                _ => None,
            };
            let stop = match (kind.as_str(), security) {
                ("stop" | "stop_removal", Some(security)) => Some(StopLine {
                    security,
                    symbol: r.try_get("symbol")?,
                    company: r.try_get("company")?,
                    percentage: r.try_get("stop_percentage")?,
                    change: r
                        .try_get::<Option<bool>, _>("stop_change")?
                        .unwrap_or(false),
                }),
                _ => None,
            };
            let trade = match security.filter(|_| income.is_none() && stop.is_none()) {
                Some(security) => Some(TradeLine {
                    security,
                    symbol: r.try_get("symbol")?,
                    company: r.try_get("company")?,
                    quote_currency: r.try_get("quote_currency")?,
                    quantity: r.try_get("quantity")?,
                    price: r.try_get("price")?,
                    fees: r.try_get("fees")?,
                    rate,
                    cost: r.try_get("cost")?,
                    cost_chf: r.try_get("cost_chf")?,
                }),
                None => None,
            };
            entries.push(PortfolioEntryLine {
                id: r.try_get("id")?,
                number: r.try_get("number")?,
                kind,
                date: date.map(|d| d.to_jiff()),
                account: r.try_get("bank_account_id")?,
                amount: r.try_get("amount")?,
                to_account: r.try_get("to_bank_account_id")?,
                to_amount: r.try_get("to_amount")?,
                member: r.try_get("member_id")?,
                author: r.try_get("author")?,
                recorded_at: at.to_jiff(),
                reason: r.try_get("reason")?,
                reverses: r.try_get("reverses")?,
                replaces: r.try_get("replaces")?,
                trade,
                income,
                stop,
            });
        }
        Ok(entries)
    }
}

impl Store {
    /// E05-REQ-28 — the security of a trade, if one is stored with a quote currency: its latest
    /// profile's, else its study's.
    pub async fn trade_security(&self, symbol: &str) -> Result<Option<TradeSecurity>, StoreError> {
        Ok(self
            .tradable_securities(Some(symbol))
            .await?
            .into_iter()
            .next())
    }

    /// Every security that a trade may name, by symbol: the form offers them.
    pub async fn trade_securities(&self) -> Result<Vec<TradeSecurity>, StoreError> {
        self.tradable_securities(None).await
    }

    async fn tradable_securities(
        &self,
        symbol: Option<&str>,
    ) -> Result<Vec<TradeSecurity>, StoreError> {
        let rows = sqlx::query(
            "SELECT s.id, s.symbol, coalesce(p.name, t.company_name) AS company, \
             coalesce(p.quote_currency, t.quote_currency) AS quote_currency \
             FROM securities s LEFT JOIN studies t ON t.security_id = s.id \
             LEFT JOIN LATERAL (SELECT name, quote_currency FROM security_profiles x \
               WHERE x.security_id = s.id ORDER BY seen_at DESC, id DESC LIMIT 1) p ON true \
             WHERE coalesce(p.quote_currency, t.quote_currency) IS NOT NULL \
             AND ($1::text IS NULL OR s.symbol = $1) ORDER BY s.symbol",
        )
        .bind(symbol)
        .fetch_all(&self.pool)
        .await?;
        rows.iter()
            .map(|r| {
                Ok(TradeSecurity {
                    id: r.try_get("id")?,
                    symbol: r.try_get("symbol")?,
                    company: r.try_get("company")?,
                    quote_currency: r.try_get("quote_currency")?,
                })
            })
            .collect::<Result<_, sqlx::Error>>()
            .map_err(Into::into)
    }

    /// E05-REQ-35 — the stored rate to CHF of `currency` on `date`, or of the latest session at
    /// most 7 days before it: its latest revision.
    pub async fn rate_on(
        &self,
        currency: &str,
        date: Date,
    ) -> Result<Option<StoredRate>, StoreError> {
        let earliest = date.checked_sub(jiff::Span::new().days(7)).unwrap_or(date);
        let row = sqlx::query(
            "SELECT session_date, rate FROM exchange_rates \
             WHERE base_currency = $1 AND quote_currency = $2 \
             AND session_date BETWEEN $3 AND $4 \
             ORDER BY session_date DESC, revision DESC LIMIT 1",
        )
        .bind(currency)
        .bind(RATE_QUOTE)
        .bind(earliest.to_sqlx())
        .bind(date.to_sqlx())
        .fetch_optional(&self.pool)
        .await?;
        let Some(row) = row else {
            return Ok(None);
        };
        let session: jiff_sqlx::Date = row.try_get("session_date")?;
        Ok(Some(StoredRate {
            currency: currency.to_string(),
            session: session.to_jiff(),
            rate: row.try_get("rate")?,
        }))
    }
}

impl JobStore {
    /// The currencies of the bank accounts, whose rates to CHF every run reads (E05-REQ-41).
    pub async fn currencies_of_bank_accounts(&self) -> Result<Vec<String>, StoreError> {
        Ok(
            sqlx::query_scalar("SELECT DISTINCT currency FROM bank_accounts ORDER BY currency")
                .fetch_all(&self.pool)
                .await?,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn held(account: u128, date: &str, quantity: i64) -> Held {
        held_in(account, "USD", date, quantity)
    }

    /// One unit a share: no split.
    fn one(_: Uuid, _: Date) -> Option<Decimal> {
        Some(Decimal::ONE)
    }

    fn short(account: u128, date: &str, available: i64, left: i64) -> Short {
        Short {
            account: Uuid::from_u128(account),
            security: Uuid::from_u128(9),
            date: date.parse().unwrap(),
            available: Decimal::from(available),
            left: Decimal::from(left),
        }
    }

    fn held_in(account: u128, currency: &str, date: &str, quantity: i64) -> Held {
        Held {
            account: Uuid::from_u128(account),
            security: Uuid::from_u128(9),
            currency: currency.to_string(),
            date: date.parse().unwrap(),
            quantity: Decimal::from(quantity),
        }
    }

    /// E05-REQ-32, 84 — through a 2:1 split in use, a sale after it takes new shares: buy 10,
    /// sell 15 after the split holds 5; sell 20 more is 5 short of the 10 held before it, on the
    /// shares of its day; a reverse 1:10 split takes ten old shares into one.
    #[test]
    fn a_sell_after_a_split_takes_new_shares() {
        let split = |date: &str, new: i64, old: i64| FeedSplit {
            date: date.parse().unwrap(),
            new_shares: Decimal::from(new),
            old_shares: Decimal::from(old),
        };
        let splits = HashMap::from([(Uuid::from_u128(9), vec![split("2027-03-10", 2, 1)])]);
        let mut trades = vec![held(1, "2027-03-01", 10), held(1, "2027-03-12", -15)];
        in_units(&mut trades, &splits);
        let per = |_: Uuid, date: Date| units_per_share(&splits[&Uuid::from_u128(9)], Some(date));
        assert_eq!(shortfall(&trades, &per), None);
        assert_eq!(
            trades.iter().map(|t| t.quantity).sum::<Decimal>(),
            Decimal::from(5)
        );
        // Sell 20 of the 20 new shares on the split's day: none left, none short.
        let mut trades = vec![held(1, "2027-03-01", 10), held(1, "2027-03-10", -20)];
        in_units(&mut trades, &splits);
        assert_eq!(shortfall(&trades, &per), None);
        // Sold before the split: the old shares count as typed.
        let mut trades = vec![held(1, "2027-03-01", 10), held(1, "2027-03-05", -15)];
        in_units(&mut trades, &splits);
        let short = shortfall(&trades, &per).unwrap();
        assert_eq!(
            (short.date, short.available, short.left),
            (
                "2027-03-05".parse().unwrap(),
                Decimal::from(10),
                Decimal::from(-5)
            )
        );
        let reverse = HashMap::from([(Uuid::from_u128(9), vec![split("2027-03-10", 1, 10)])]);
        let mut trades = vec![held(1, "2027-03-01", 100), held(1, "2027-03-12", -10)];
        in_units(&mut trades, &reverse);
        let per = |_: Uuid, date: Date| units_per_share(&reverse[&Uuid::from_u128(9)], Some(date));
        assert_eq!(shortfall(&trades, &per), None);
        let mut trades = vec![held(1, "2027-03-01", 100), held(1, "2027-03-12", -11)];
        in_units(&mut trades, &reverse);
        assert!(shortfall(&trades, &per).is_some());
    }

    /// Review of #375, m1 — 10 shares, a 1:3 split, sold 3 and 0.333333, then a 10:1 split: none
    /// held, as the page reads it; two bank accounts with 0.0000006 share each hold none either.
    #[test]
    fn a_remainder_is_none_in_each_account_on_one_basis() {
        let split = |date: &str, new: i64, old: i64| FeedSplit {
            date: date.parse().unwrap(),
            new_shares: Decimal::from(new),
            old_shares: Decimal::from(old),
        };
        let in_use = vec![split("2027-03-10", 1, 3), split("2027-03-20", 10, 1)];
        let splits = HashMap::from([(Uuid::from_u128(9), in_use.clone())]);
        let mut sold = vec![
            held(1, "2027-03-01", 10),
            held(1, "2027-03-12", -3),
            Held {
                quantity: "-0.333333".parse().unwrap(),
                ..held(1, "2027-03-12", 0)
            },
        ];
        in_units(&mut sold, &splits);
        assert!(!held_by_an_account(&sold, &in_use));
        let mut kept = vec![held(1, "2027-03-01", 10), held(1, "2027-03-12", -3)];
        in_units(&mut kept, &splits);
        assert!(held_by_an_account(&kept, &in_use));
        let tiny = |account: u128| Held {
            quantity: "0.0000006".parse().unwrap(),
            ..held(account, "2027-03-25", 0)
        };
        assert!(!held_by_an_account(&[tiny(1), tiny(2)], &[]));
    }

    /// E05-REQ-32 — each case of the story, with the quantity held on the day.
    #[test]
    fn a_sell_takes_only_what_the_account_holds_that_day() {
        let buy = held(1, "2027-03-01", 15);
        // Sell 20 of 15 held.
        assert_eq!(
            shortfall(&[buy.clone(), held(1, "2027-03-05", -20)], &one),
            Some(short(1, "2027-03-05", 15, -5))
        );
        // A sell dated before the buy.
        assert_eq!(
            shortfall(&[buy.clone(), held(1, "2027-02-20", -5)], &one),
            Some(short(1, "2027-02-20", 0, -5))
        );
        // From bank B, of shares held in A.
        assert_eq!(
            shortfall(&[buy.clone(), held(2, "2027-03-05", -5)], &one),
            Some(short(2, "2027-03-05", 0, -5))
        );
        // A buy and a sell of the same day count together, whatever their order.
        assert_eq!(
            shortfall(&[held(1, "2027-03-01", -15), buy.clone()], &one),
            None
        );
        assert_eq!(
            shortfall(&[buy.clone(), held(1, "2027-03-05", -15)], &one),
            None
        );
        // The earliest day of all the holdings.
        assert_eq!(
            shortfall(
                &[held(2, "2027-03-09", -1), held(1, "2027-03-02", -1)],
                &one
            ),
            Some(short(1, "2027-03-02", 0, -1))
        );
    }

    /// E05-REQ-33 — 10 bought in USD; the provider then quotes EUR.
    #[test]
    fn shares_of_one_security_stay_in_one_quote_currency() {
        let d = |text: &str| -> Date { text.parse().unwrap() };
        let usd = held_in(1, "USD", "2027-03-01", 10);
        let both = Some((d("2027-03-03"), vec!["EUR".to_string(), "USD".to_string()]));
        // Sold out in USD, then bought in EUR, the same day or later: one currency at a time.
        let sold = held_in(1, "USD", "2027-03-02", -10);
        let eur = held_in(1, "EUR", "2027-03-03", 10);
        assert_eq!(
            currencies_mixed(&[usd.clone(), sold, eur.clone()], &one),
            None
        );
        let sold_same_day = held_in(1, "USD", "2027-03-03", -10);
        assert_eq!(
            currencies_mixed(&[usd.clone(), sold_same_day, eur.clone()], &one),
            None
        );
        // The sell corrected to 4, or cancelled: USD and EUR held together.
        let four = held_in(1, "USD", "2027-03-02", -4);
        assert_eq!(
            currencies_mixed(&[usd.clone(), four, eur.clone()], &one),
            both
        );
        assert_eq!(currencies_mixed(&[usd.clone(), eur.clone()], &one), both);
        // In two bank accounts, together.
        let other = held_in(2, "EUR", "2027-03-03", 10);
        assert_eq!(currencies_mixed(&[usd.clone(), other], &one), both);
        // A sell in EUR of shares held in USD.
        let wrong = held_in(1, "EUR", "2027-03-03", -10);
        assert_eq!(currencies_mixed(&[usd, wrong], &one), both);
    }
}
