//! The group's one portfolio (epic 5, stories 1 to 3): bank accounts, each in one currency, with
//! deposits, withdrawals and transfers; buys and sells of securities, with the holdings and their
//! cost in the quote currency and in CHF; the opening balances of a group that starts with holdings
//! and cash; and the correction or cancellation of an entry by a reversal that keeps it (INV-4,
//! AD-9).
//!
//! Every value of the page is calculated here, with exact decimals (INV-5, AD-10); the browser
//! only writes them. Every member reads the portfolio, amounts included; the studies level changes
//! it (`RecordTrades`). No key reads or changes it: both permissions are closed to agents, and no
//! function of the agents names them (INV-14, E05-REQ-24).

use crate::entry::number;
use crate::holdings::{self, Trade};
use crate::provider::checked_ticker;
use crate::splits::open_splits_json;
use crate::studies::{price_on_new_shares, session_is_stale};
use crate::valuation;
use crate::{Caller, Permission, Refusal, Services};
use jiff::Timestamp;
use jiff::civil::Date;
use rust_decimal::Decimal;
use serde_json::{Value, json};
use std::collections::{BTreeMap, HashMap, HashSet};
use steadyinvest_core::currency::is_active_currency;
use steadyinvest_core::risk::convert;
use steadyinvest_core::rounding::DISPLAY_ROUNDING;
use steadyinvest_ingestion::subunit::subunit_major;
use steadyinvest_store::{
    BankAccountLine, CashEntry, CashKind, DividendFacts, FeedSplit, IncomeEntry, IncomeKind,
    OpenSplit, OpeningHolding, PortfolioCommand, PortfolioEntry, PortfolioEntryLine,
    PortfolioOutcome, Recorded, Refund, StoredRate, TradeEntry, TradeKind, TradeRate,
    TradeSecurity,
};
use uuid::Uuid;

/// E05-REQ-03
pub const BANK_ACCOUNT_NAME_MAX: usize = 60;
/// The reason of a correction or a cancellation (E05-REQ-19).
pub const REASON_MAX: usize = 500;
/// E05-REQ-11 — cash carries cents at most.
pub const CASH_DECIMALS: u32 = 2;
/// E05-REQ-29 — a quantity carries 6 decimals at most (funds and ETFs trade fractions).
pub const QUANTITY_DECIMALS: u32 = 6;
/// Digits before the point of a quantity or a price: far beyond any trade, and the products of
/// the holdings stay within the range of exact decimals.
const WHOLE_DIGITS_MAX: u32 = 12;
/// The currency of the portfolio's totals.
const CHF: &str = "CHF";
/// E05-REQ-64, 65 — what a fee or other income is for.
pub const DESCRIPTION_MAX: usize = 200;
/// A setting or a removal of a stop reads the entries again at most so many times while others
/// are written.
const STOP_TRIES: usize = 3;

/// E05-REQ-58 — the country of a security's exchange, from the suffix of its symbol (EODHD's
/// exchange codes), proposed as the country that withheld a dividend's tax; none for an exchange
/// this table does not know. The member may change it.
pub fn exchange_country(symbol: &str) -> Option<&'static str> {
    let (_, exchange) = symbol.rsplit_once('.')?;
    Some(match exchange {
        "SW" | "VX" => "CH",
        "US" | "NYSE" | "NASDAQ" => "US",
        "LSE" | "IL" => "GB",
        "XETRA" | "F" | "BE" | "DU" | "HM" | "HA" | "MU" | "STU" => "DE",
        "PA" => "FR",
        "AS" => "NL",
        "BR" => "BE",
        "MI" => "IT",
        "MC" => "ES",
        "LS" => "PT",
        "VI" => "AT",
        "IR" => "IE",
        "ST" => "SE",
        "CO" => "DK",
        "OL" => "NO",
        "HE" => "FI",
        "TO" | "V" | "NEO" => "CA",
        "AU" => "AU",
        "HK" => "HK",
        "T" => "JP",
        _ => return None,
    })
}

/// An entry of cash as the page sends it, before its checks. A bank account or a member left out is
/// the only one there is, when there is only one (E05-REQ-06, 10).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CashRequest {
    /// `deposit`, `withdrawal` or `transfer`.
    pub kind: String,
    pub date: String,
    pub bank_account: Option<Uuid>,
    pub amount: String,
    pub to_bank_account: Option<Uuid>,
    pub to_amount: Option<String>,
    /// The contributor of a deposit, the member that a withdrawal is paid to.
    pub member: Option<Uuid>,
    /// A buy or a sell (`amount` is then its settled amount): the symbol of its security, ...
    pub security: Option<String>,
    pub quantity: Option<String>,
    /// ... the price in the quote currency, the fees in the bank account's currency, ...
    pub price: Option<String>,
    pub fees: Option<String>,
    /// ... and the rate to CHF that the member typed when none is stored (E05-REQ-36).
    pub rate: Option<String>,
    /// The trade preview of a correction: the entry it replaces, whose rate to CHF it keeps.
    pub corrects: Option<Uuid>,
    /// An opening holding: its total cost in the quote currency and in CHF (E05-REQ-42).
    pub cost: Option<String>,
    pub cost_chf: Option<String>,
    /// A dividend (`amount` is then its settled amount, `security` its security): the currency of
    /// its gross amount and tax withheld, the quote currency when left out, ...
    pub currency: Option<String>,
    pub gross: Option<String>,
    pub withheld: Option<String>,
    /// ... the country that withheld the tax (or that a withholding refund comes from) ...
    pub country: Option<String>,
    /// ... and its ex-dividend date, optional (E05-REQ-56 to 59).
    pub ex_date: Option<String>,
    /// A fee or other income: what it is for (E05-REQ-64, 65).
    pub description: Option<String>,
    /// Other income: a withholding refund, and the dividend it refunds, optional (E05-REQ-66).
    pub refund: bool,
    pub refunds: Option<Uuid>,
    /// E03-REQ-197 — the member confirmed that the entry brings back the archived study of its
    /// security.
    pub confirm_archived: bool,
}

/// A security held, summed over the bank accounts (E05-REQ-38), with its market value (story 4).
#[derive(Debug, Clone)]
pub struct HoldingView {
    pub security: TradeSecurity,
    pub quantity: Decimal,
    /// Per share, in the quote currency, fees included (E05-REQ-33).
    pub average: Decimal,
    /// The cost in the quote currency, to the cent: the quantity × the average of each account.
    pub cost: Decimal,
    /// The cost in CHF at the rate of each purchase, to the cent (E05-REQ-34, 37).
    pub cost_chf: Decimal,
    /// Each bank account's quantity, by the order of the accounts.
    pub accounts: Vec<(Uuid, Decimal)>,
    /// The net dividends it brought, in CHF, to the cent; none before its first dividend
    /// (E05-REQ-63).
    pub dividends_chf: Option<Decimal>,
    /// Its splits that wait for a decision (E05-REQ-92).
    pub open_splits: Vec<OpenSplit>,
    /// The latest close, on the shares of now, in the quote currency (E05-REQ-50).
    pub close: Option<HeldClose>,
    /// The latest stored rate to CHF of the quote currency; none for CHF (E05-REQ-46).
    pub rate: Option<StoredRate>,
    /// That rate is older than 7 calendar days (E05-REQ-51).
    pub rate_stale: bool,
    /// The market value in the quote currency and in CHF, to the cent; none without a close or a
    /// rate (E05-REQ-46).
    pub value: Option<Decimal>,
    pub value_chf: Option<Decimal>,
    /// The market value minus the cost, in the quote currency and in CHF (E05-REQ-47).
    pub gain: Option<Decimal>,
    pub gain_chf: Option<Decimal>,
    /// Its share of the portfolio's value in CHF, cash included, in percent (E05-REQ-48).
    pub weight: Option<Decimal>,
    /// Why its value may not hold: `split_waiting` while a split suspends the security
    /// (E05-REQ-81). A split in use is read into the quantity and the close alike (E05-REQ-84).
    pub provisional: Option<&'static str>,
    /// The first day whose sales took a bank account below zero (lead decision 2026-12-23): a
    /// split that came into use without a member may do it. No value, gain or weight then: the
    /// totals leave it out until the entries are corrected.
    pub negative_day: Option<Date>,
    /// A bank account's quantity of it is out of the range of exact decimals through its splits
    /// (review of story 7): that account's shares and cost are left out, and so are its value,
    /// gain and weight, named as not calculated.
    pub not_calculated: bool,
    /// The latest validation of its study at the latest price, as the studies list reads it; none
    /// without a validated study (E05-REQ-53).
    pub zone: Option<crate::studies::AtPrice>,
    /// The price that zone is read at, when it is not the close of the value: a price typed in
    /// the study, or another session (E05-REQ-53, lead decision 2026-12-22).
    pub zone_price: Option<crate::studies::LatestPrice>,
    /// Its trailing stop, the club's rule (E05-REQ-74 to 76); one row per security carries it.
    pub stop: Option<StopView>,
}

/// A trailing stop that stands, as the page shows it (E05-REQ-69, 74, 75): the club's rule, not
/// part of the NAIC method (INV-7).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StopView {
    pub percentage: Decimal,
    /// The day it was set: its highest close counts from that day's close.
    pub since: Date,
    /// The day of its latest change of percentage, if any.
    pub changed_on: Option<Date>,
    /// The highest close of the provider since then, on the shares of now; none without a close.
    pub highest: Option<crate::stops::StopClose>,
    /// The highest close times one minus the percentage, exact.
    pub level: Option<Decimal>,
    /// The latest close of the provider, on the shares of now.
    pub close: Option<crate::stops::StopClose>,
    /// From the latest close down to the level, in percent of the close.
    pub distance: Option<Decimal>,
    /// What the holding would lose from the latest close down to the level, in CHF.
    pub fall_chf: Option<Decimal>,
    /// The latest close is at or below the level (E05-REQ-75).
    pub reached: bool,
    /// A split waits (E05-REQ-81): no level, and no « stop reached », until it is decided.
    pub provisional: bool,
}

/// The latest close of a held security (E05-REQ-46, 50).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HeldClose {
    /// In the quote currency of the holding, its main unit (GBP), on the shares of now.
    pub close: Decimal,
    pub session: Date,
    /// More than 7 calendar days before today (E04-REQ-50).
    pub stale: bool,
    /// A price that a member typed in a study, by its author's name, which stands in only while
    /// the security has no close of the provider, empty when the author is no longer known (the
    /// page then says « typed by hand »); `None` for a close.
    pub typed_by: Option<String>,
}

/// A cause that makes the totals and the weights incomplete (E05-REQ-52), named on the page.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum Incomplete {
    /// A holding never priced.
    NoPrice { symbol: String },
    /// A holding whose latest close is older than 7 calendar days.
    StalePrice { symbol: String, session: Date },
    /// A holding whose latest close is in another currency than its quote currency.
    PriceCurrency { symbol: String, currency: String },
    /// A currency without a stored rate to CHF, and the holdings and bank accounts in it.
    NoRate { currency: String, of: Vec<String> },
    /// A currency whose latest rate to CHF is older than 7 calendar days.
    StaleRate {
        currency: String,
        session: Date,
        of: Vec<String>,
    },
    /// A holding whose value is provisional (E05-REQ-81): `split_waiting`.
    Provisional { symbol: String, why: &'static str },
    /// A holding whose value is out of the range of exact decimals: left out.
    NotCalculated { symbol: String },
    /// A holding whose quantity went below zero in a bank account on `date`: left out until the
    /// entries are corrected (lead decision 2026-12-23).
    NegativeDay { symbol: String, date: Date },
    /// The portfolio's value is zero or below (cash below zero larger than the holdings): no
    /// weight reads.
    NoWeight,
    /// A deposit, opening cash or withdrawal in a currency without a stored rate on its date or at
    /// most 7 days before (E05-REQ-35): the contributions of the chart leave it out (story 9).
    NoContributionRate { currency: String, date: Date },
}

/// The totals of the Portfolio page in CHF (E05-REQ-49): each a sum of what is known; the causes
/// of the page say what they leave out.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Totals {
    /// The holdings' value plus the cash.
    pub value_chf: Decimal,
    pub holdings_value_chf: Decimal,
    /// The cost of every holding.
    pub cost_chf: Decimal,
    /// The cost of the holdings that have a value in CHF: the gain is their value minus it.
    pub valued_cost_chf: Decimal,
    /// The gain of the holdings that have a value.
    pub gain_chf: Decimal,
    /// The cash's share of the value, in percent; none without a bank account or a value.
    pub cash_weight: Option<Decimal>,
}

/// What the trade form shows while the member types (E05-REQ-30, 31, 35, 36): every value comes
/// from here, none from the browser (AD-10).
#[derive(Debug, Clone, Default)]
pub struct TradePreview {
    pub quote_currency: Option<String>,
    pub company: Option<String>,
    pub account_currency: Option<String>,
    /// Quantity × price ± fees, when the bank account holds the quote currency.
    pub proposed_amount: Option<Decimal>,
    /// The rate that the settled amount implies, when the bank account holds another currency.
    pub implied_rate: Option<Decimal>,
    /// The stored rate to CHF that the trade will keep, for a bank account not in CHF.
    pub rate: Option<StoredRate>,
    /// No stored rate meets E05-REQ-35: the member types it.
    pub rate_needed: bool,
    /// A buy is refused: shares bought in this former quote currency are still held (E05-REQ-33).
    pub currency_held: Option<String>,
    /// A dividend: the country of the security's exchange, proposed as the country that withheld
    /// the tax (E05-REQ-58).
    pub country: Option<&'static str>,
    /// The splits of the security that await a decision, announced ones too: an entry dated on or
    /// after a split's day is on the new shares, and the form says so (E05-REQ-82).
    pub open_splits: Vec<OpenSplit>,
}

/// A member that an entry may name: an account, open or closed (E05-REQ-09).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NamedMember {
    pub id: Uuid,
    pub name: String,
    pub closed: bool,
}

/// A bank account with its cash.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AccountView {
    pub line: BankAccountLine,
    /// In the account's currency: the sum of its entries that no reversal took back.
    pub cash: Decimal,
    /// In CHF, at the latest stored rate, to the cent; none without a rate (E05-REQ-90).
    pub cash_chf: Option<Decimal>,
    /// The latest stored rate to CHF; none for an account in CHF.
    pub rate: Option<StoredRate>,
    /// The current or latest period below zero: its first day, and the day the cash came back to
    /// zero or more, if it did (E05-REQ-16).
    pub negative: Option<(Date, Option<Date>)>,
}

/// The Portfolio page, every value calculated.
#[derive(Debug, Clone)]
pub struct PortfolioView {
    pub may_record: bool,
    /// Today in the installation's time zone: no entry is dated later (E05-REQ-12).
    pub today: Date,
    pub accounts: Vec<AccountView>,
    /// The cash of the accounts that have a rate, in CHF (E05-REQ-15).
    pub total_chf: Decimal,
    /// The accounts that the total leaves out, for lack of a rate (E05-REQ-90).
    pub left_out: Vec<String>,
    pub members: Vec<NamedMember>,
    /// The only open member, whom the forms name without asking (E05-REQ-10).
    pub only_member: Option<Uuid>,
    /// Newest first (E05-REQ-21).
    pub entries: Vec<PortfolioEntryLine>,
    /// The securities held, by symbol; a sold-out one is left out (E05-REQ-38, 39).
    pub holdings: Vec<HoldingView>,
    /// The securities that a trade may name, for the form (E05-REQ-28).
    pub securities: Vec<TradeSecurity>,
    /// The portfolio's value, cost, gain and cash in CHF (E05-REQ-49).
    pub totals: Totals,
    /// Why the totals and the weights are incomplete; empty when they are not (E05-REQ-52).
    pub incomplete: Vec<Incomplete>,
    /// The chart of the value and the contributions, the time-weighted return and the gain or
    /// loss now (story 9).
    pub history: crate::history::History,
    /// What each entry of a trailing stop did, by its number (E05-REQ-77).
    pub stop_acts: HashMap<i32, crate::stops::StopAct>,
    /// What each confirmed split did to the holdings, in the order of the decisions (E05-REQ-79).
    pub split_rescales: Vec<steadyinvest_store::SplitRescaleLine>,
}

/// What the stop form shows while the member types a percentage (E05-REQ-71): the level it would
/// give, from the highest close that the stop keeps, or from today's for a new stop, and the stop
/// that stands now. Nothing is written.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StopPreview {
    pub percentage: Decimal,
    pub highest: Option<crate::stops::StopClose>,
    pub level: Option<Decimal>,
    /// The stop that stands, if any.
    pub current: Option<StopView>,
}

/// PURE (E05-REQ-69, 70, 74, 75): the trailing stop of a holding that has one, from the closes of
/// the provider since it was set.
fn stop_view(h: &HoldingView, stop: &crate::stops::StandingStop, market: &Market) -> StopView {
    let mut view = StopView {
        percentage: stop.percentage,
        since: stop.since,
        changed_on: stop.changed_on,
        highest: None,
        level: None,
        close: None,
        distance: None,
        fall_chf: None,
        reached: false,
        provisional: h.provisional.is_some(),
    };
    if view.provisional {
        return view;
    }
    let facts = market
        .closes
        .get(&h.security.id)
        .map(Vec::as_slice)
        .unwrap_or_default();
    let in_use = market.in_use(h.security.id, None);
    let closes = crate::stops::provider_closes(
        facts,
        market.first_seen.get(&h.security.id),
        &in_use,
        &h.security.quote_currency,
    );
    view.highest = crate::stops::highest_close(&closes, stop.since, stop.set_at);
    view.close = closes.last().copied();
    view.level = view
        .highest
        .and_then(|c| crate::stops::level(c.close, stop.percentage));
    if let (Some(level), Some(close)) = (view.level, view.close) {
        view.reached = close.close <= level;
        view.distance = crate::stops::distance(close.close, level);
        let rate = if h.security.quote_currency == CHF {
            Some(Decimal::ONE)
        } else {
            h.rate.as_ref().map(|r| r.rate)
        };
        view.fall_chf =
            rate.and_then(|r| crate::stops::fall_chf(close.close, level, h.quantity, r));
    }
    view
}

/// One movement of the cash of a bank account: signed, in its currency.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Movement {
    pub account: Uuid,
    pub date: Date,
    pub amount: Decimal,
}

/// PURE: the movements of the entries that count: every entry but a reversal and an entry that a
/// reversal took back. A correction's replacement counts in place of the entry it replaces.
pub(crate) fn movements(entries: &[PortfolioEntryLine]) -> Vec<Movement> {
    let reversed: HashSet<Uuid> = entries.iter().filter_map(|e| e.reverses).collect();
    let mut found = Vec::new();
    for e in entries {
        if reversed.contains(&e.id) {
            continue;
        }
        let (Some(date), Some(account), Some(amount)) = (e.date, e.account, e.amount) else {
            continue;
        };
        match e.kind.as_str() {
            // Opening cash adds to the cash as a deposit does (E05-REQ-43); an opening holding
            // moves none (E05-REQ-42).
            "deposit" | "opening_cash" => found.push(Movement {
                account,
                date,
                amount,
            }),
            "withdrawal" => found.push(Movement {
                account,
                date,
                amount: -amount,
            }),
            // A buy takes its settled amount from the cash, a sell adds it (E05-REQ-26, 27).
            "buy" => found.push(Movement {
                account,
                date,
                amount: -amount,
            }),
            // A dividend adds its settled amount, other income its amount; a fee takes its amount
            // (E05-REQ-56, 64, 65).
            "sell" | "dividend" | "other_income" => found.push(Movement {
                account,
                date,
                amount,
            }),
            "fee" => found.push(Movement {
                account,
                date,
                amount: -amount,
            }),
            "transfer" => {
                found.push(Movement {
                    account,
                    date,
                    amount: -amount,
                });
                if let (Some(to), Some(arriving)) = (e.to_account, e.to_amount) {
                    found.push(Movement {
                        account: to,
                        date,
                        amount: arriving,
                    });
                }
            }
            _ => {}
        }
    }
    found
}

/// PURE: the cash of an account.
pub(crate) fn cash_of(account: Uuid, movements: &[Movement]) -> Decimal {
    movements
        .iter()
        .filter(|m| m.account == account)
        .map(|m| m.amount)
        .sum()
}

/// PURE (E05-REQ-16): the current or latest period below zero of the account: the first day at
/// whose end its cash is below zero, and the day at whose end it came back to zero or more, or
/// none while it is below zero still. An account that recovered and fell again shows only its
/// latest fall, so that a period never covers days above zero. The entries of one day count
/// together, whatever the order of their recording.
pub(crate) fn negative_span(account: Uuid, movements: &[Movement]) -> Option<(Date, Option<Date>)> {
    let mut by_day: BTreeMap<Date, Decimal> = BTreeMap::new();
    for m in movements.iter().filter(|m| m.account == account) {
        *by_day.entry(m.date).or_default() += m.amount;
    }
    let mut cash = Decimal::ZERO;
    let mut first = None;
    let mut until = None;
    for (day, change) in by_day {
        let was_negative = cash < Decimal::ZERO;
        cash += change;
        if cash < Decimal::ZERO {
            if !was_negative {
                first = Some(day);
                until = None;
            }
        } else if was_negative {
            until = Some(day);
        }
    }
    first.map(|first| (first, until))
}

/// A bank account name, its spaces folded: 1 to 60 characters, no control character; and its key
/// in lower case, so that "UBS CHF" and "ubs chf" are one name (E05-REQ-03).
fn checked_account_name(name: &str) -> Result<(String, String), Refusal> {
    let name = name.split_whitespace().collect::<Vec<_>>().join(" ");
    let count = name.chars().count();
    if count == 0 || count > BANK_ACCOUNT_NAME_MAX || name.chars().any(char::is_control) {
        return Err(Refusal::InvalidBankAccountName {
            max: BANK_ACCOUNT_NAME_MAX,
        });
    }
    let key = name.to_lowercase();
    Ok((name, key))
}

/// E05-REQ-04 — an active ISO 4217 code, as typed: "chf" is refused, not turned into CHF, and a
/// typo such as "CFH" is refused, since the currency of a bank account never changes. A unit of
/// hundredths such as GBX is refused too: cash is kept in the main currency, whose rate a run reads.
fn checked_currency(currency: &str) -> Result<String, Refusal> {
    let fine = is_active_currency(currency) && subunit_major(currency).is_none();
    fine.then(|| currency.to_string())
        .ok_or(Refusal::InvalidBankAccountCurrency)
}

/// E05-REQ-11 — above zero, at most 2 decimals; stored with exactly 2. `number` takes at most 15
/// digits before the point, which `numeric(20, 2)` always holds.
fn checked_amount(text: &str) -> Result<Decimal, Refusal> {
    let amount = number(text).map_err(|_| Refusal::InvalidAmount {
        decimals: CASH_DECIMALS,
    })?;
    if amount <= Decimal::ZERO || amount.normalize().scale() > CASH_DECIMALS {
        return Err(Refusal::InvalidAmount {
            decimals: CASH_DECIMALS,
        });
    }
    let mut amount = amount.normalize();
    amount.rescale(CASH_DECIMALS);
    Ok(amount)
}

/// E05-REQ-12 — a day written `2026-12-22`, not after today in the installation's time zone.
fn checked_date(text: &str, today: Date) -> Result<Date, Refusal> {
    let text = text.trim();
    let date: Date = (text.len() == 10)
        .then(|| text.parse().ok())
        .flatten()
        .ok_or(Refusal::InvalidDate)?;
    if date > today {
        return Err(Refusal::FutureDate {
            today: today.to_string(),
        });
    }
    Ok(date)
}

/// E05-REQ-19 — 1 to 500 characters once trimmed, line breaks allowed, no other control character.
pub(crate) fn checked_reason(reason: &str) -> Result<String, Refusal> {
    let reason = reason.trim();
    let count = reason.chars().count();
    let allowed = |c: char| !c.is_control() || matches!(c, '\n' | '\r' | '\t');
    if count == 0 || count > REASON_MAX || !reason.chars().all(allowed) {
        return Err(Refusal::InvalidReason { max: REASON_MAX });
    }
    Ok(reason.to_string())
}

/// A decimal above zero with at most `decimals` decimals and `WHOLE_DIGITS_MAX` digits before the
/// point.
fn positive(text: &str, decimals: u32) -> Option<Decimal> {
    let value = number(text).ok()?.normalize();
    let whole = value.trunc().abs();
    let fits = whole < Decimal::from(10_i64.pow(WHOLE_DIGITS_MAX));
    (value > Decimal::ZERO && value.scale() <= decimals && fits).then_some(value)
}

/// E05-REQ-29 — above zero, 6 decimals at most.
fn checked_quantity(text: Option<&str>) -> Result<Decimal, Refusal> {
    positive(text.unwrap_or(""), QUANTITY_DECIMALS).ok_or(Refusal::InvalidQuantity {
        decimals: QUANTITY_DECIMALS,
    })
}

/// E05-REQ-29 — above zero, with the decimals given (10 at most, as any number the page sends).
fn checked_price(text: Option<&str>) -> Result<Decimal, Refusal> {
    positive(text.unwrap_or(""), 10).ok_or(Refusal::InvalidPrice)
}

/// E05-REQ-29 — zero or more, in cents, 15 digits at most before the point (`number`); left
/// empty, none.
fn checked_fees(text: Option<&str>) -> Result<Decimal, Refusal> {
    let text = text.map(str::trim).unwrap_or("");
    if text.is_empty() {
        return Ok(Decimal::new(0, CASH_DECIMALS));
    }
    let refused = || Refusal::InvalidFees {
        decimals: CASH_DECIMALS,
    };
    let fees = number(text).map_err(|_| refused())?.normalize();
    if fees < Decimal::ZERO || fees.scale() > CASH_DECIMALS {
        return Err(refused());
    }
    let mut fees = fees;
    fees.rescale(CASH_DECIMALS);
    Ok(fees)
}

/// E05-REQ-45 — a total cost of an opening holding: above zero, in cents, 15 digits at most before
/// the point (`number`), as an amount of cash.
fn checked_cost(text: Option<&str>) -> Result<Decimal, Refusal> {
    checked_amount(text.unwrap_or("")).map_err(|_| Refusal::InvalidCost {
        decimals: CASH_DECIMALS,
    })
}

/// E05-REQ-36 — a typed rate to CHF: above zero, 10 decimals at most.
fn checked_rate(text: &str) -> Result<Decimal, Refusal> {
    positive(text, 10).ok_or(Refusal::InvalidRate)
}

/// E05-REQ-56 — a gross dividend: above zero, in cents, as an amount of cash.
fn checked_gross(text: Option<&str>) -> Result<Decimal, Refusal> {
    checked_amount(text.unwrap_or("")).map_err(|_| Refusal::InvalidGross {
        decimals: CASH_DECIMALS,
    })
}

/// E05-REQ-57 — the tax withheld, as typed from the statement: zero or more, in cents, never more
/// than the gross amount. Left empty, it is refused: no rate fills it.
fn checked_withheld(text: Option<&str>, gross: Decimal) -> Result<Decimal, Refusal> {
    let refused = || Refusal::InvalidWithheld {
        decimals: CASH_DECIMALS,
    };
    let text = given(text).ok_or_else(refused)?;
    let withheld = number(text).map_err(|_| refused())?.normalize();
    if withheld < Decimal::ZERO || withheld.scale() > CASH_DECIMALS || withheld > gross {
        return Err(refused());
    }
    let mut withheld = withheld;
    withheld.rescale(CASH_DECIMALS);
    Ok(withheld)
}

/// E05-REQ-58, 66 — a country as two letters (ISO 3166 alpha-2), kept in capitals.
fn checked_country(text: Option<&str>) -> Result<String, Refusal> {
    let text = given(text)
        .ok_or(Refusal::InvalidCountry)?
        .to_ascii_uppercase();
    let fine = text.len() == 2 && text.bytes().all(|b| b.is_ascii_uppercase());
    fine.then_some(text).ok_or(Refusal::InvalidCountry)
}

/// E05-REQ-64, 65 — what a fee or other income is for: 1 to 200 characters on one line, its
/// spaces folded.
fn checked_description(text: Option<&str>) -> Result<String, Refusal> {
    let text = text
        .unwrap_or("")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");
    let count = text.chars().count();
    if count == 0 || count > DESCRIPTION_MAX || text.chars().any(char::is_control) {
        return Err(Refusal::InvalidDescription {
            max: DESCRIPTION_MAX,
        });
    }
    Ok(text)
}

/// What a correction keeps of the trade it replaces: the quote currency it was recorded in, and
/// its rate to CHF on the same day and bank account.
#[derive(Debug, Clone)]
struct Kept {
    account: Uuid,
    date: Date,
    security: Uuid,
    quote_currency: String,
    rate: Option<TradeRate>,
}

/// A security quoted in hundredths (GBX…) trades in its main currency (GBP): prices are kept in
/// main units (owner, « vraies valeurs »), and a bank account in pounds holds its quote currency.
fn main_unit(mut security: TradeSecurity) -> TradeSecurity {
    if let Some(major) = subunit_major(&security.quote_currency) {
        security.quote_currency = major.to_string();
    }
    security
}

/// A field left empty is no field.
fn given(text: Option<&str>) -> Option<&str> {
    text.map(str::trim).filter(|t| !t.is_empty())
}

/// What the checks of an entry read: the bank accounts, the members and today.
struct Context {
    accounts: Vec<BankAccountLine>,
    members: Vec<NamedMember>,
    today: Date,
}

impl Context {
    fn account(&self, id: Uuid) -> Result<&BankAccountLine, Refusal> {
        self.accounts
            .iter()
            .find(|a| a.id == id)
            .ok_or(Refusal::UnknownBankAccount)
    }

    /// The account named, or the only one there is (E05-REQ-06).
    fn account_or_only(&self, id: Option<Uuid>) -> Result<&BankAccountLine, Refusal> {
        match (id, self.accounts.as_slice()) {
            (Some(id), _) => self.account(id),
            (None, [only]) => Ok(only),
            (None, _) => Err(Refusal::BankAccountNeeded),
        }
    }

    /// E05-REQ-09, 10 — the member named, open or closed, or the only open member there is.
    fn member_or_only(&self, id: Option<Uuid>) -> Result<Uuid, Refusal> {
        match id {
            Some(id) if self.members.iter().any(|m| m.id == id) => Ok(id),
            Some(_) => Err(Refusal::UnknownContributor),
            None => only_open(&self.members).ok_or(Refusal::MemberNeeded),
        }
    }

    /// E05-REQ-07 to 14 — what is stored, or the first refusal.
    fn checked(&self, request: &CashRequest) -> Result<CashEntry, Refusal> {
        let kind = match request.kind.as_str() {
            "deposit" => CashKind::Deposit,
            "withdrawal" => CashKind::Withdrawal,
            "transfer" => CashKind::Transfer,
            // E05-REQ-43 — the contributor follows the rules of a deposit.
            "opening_cash" => CashKind::OpeningCash,
            _ => return Err(Refusal::InvalidInput { name: "kind" }),
        };
        let date = checked_date(&request.date, self.today)?;
        let amount = checked_amount(&request.amount)?;
        if kind != CashKind::Transfer {
            let account = self.account_or_only(request.bank_account)?;
            return Ok(CashEntry {
                kind,
                date,
                account: account.id,
                amount,
                to_account: None,
                to_amount: None,
                member: Some(self.member_or_only(request.member)?),
            });
        }
        let (Some(from), Some(to)) = (request.bank_account, request.to_bank_account) else {
            return Err(Refusal::BankAccountNeeded);
        };
        let (from, to) = (self.account(from)?, self.account(to)?);
        if from.id == to.id {
            return Err(Refusal::SameBankAccount);
        }
        let to_amount = checked_amount(request.to_amount.as_deref().unwrap_or(""))?;
        // E05-REQ-14 — between two accounts of one currency, what leaves arrives.
        if from.currency == to.currency && amount != to_amount {
            return Err(Refusal::TransferAmountsDiffer);
        }
        Ok(CashEntry {
            kind,
            date,
            account: from.id,
            amount,
            to_account: Some(to.id),
            to_amount: Some(to_amount),
            member: None,
        })
    }
}

/// The only open member, if exactly one is open.
fn only_open(members: &[NamedMember]) -> Option<Uuid> {
    let mut open = members.iter().filter(|m| !m.closed);
    match (open.next(), open.next()) {
        (Some(only), None) => Some(only.id),
        _ => None,
    }
}

/// The trades that stand, as the holdings read them.
fn standing_trades(
    entries: &[PortfolioEntryLine],
    accounts: &[BankAccountLine],
) -> Vec<(String, Trade)> {
    let reversed: HashSet<Uuid> = entries.iter().filter_map(|e| e.reverses).collect();
    let currency: HashMap<Uuid, &str> = accounts
        .iter()
        .map(|a| (a.id, a.currency.as_str()))
        .collect();
    entries
        .iter()
        .filter(|e| !reversed.contains(&e.id))
        .filter_map(|e| {
            let t = e.trade.as_ref()?;
            let account = e.account?;
            let trade = Trade {
                account,
                security: t.security,
                date: e.date?,
                number: e.number,
                // An opening holding adds its shares as a buy does.
                buy: e.kind != "sell",
                quantity: t.quantity,
                price: t.price.unwrap_or_default(),
                fees: t.fees.unwrap_or_default(),
                settled: e.amount.unwrap_or_default(),
                same_currency: currency.get(&account).copied() == Some(t.quote_currency.as_str()),
                rate_chf: t.rate.map_or(Decimal::ONE, |r| r.rate),
                opening: t.cost.zip(t.cost_chf),
            };
            Some((t.quote_currency.clone(), trade))
        })
        .collect()
}

/// PURE (E05-REQ-78, 79): what a split of `security` dated `date` does to its holdings: for each
/// bank account that held it at the end of the eve, its quantity and average cost per share, on the
/// shares of now, through the splits in use `before` the decision, and through those in use `after` it, with its cost in
/// CHF, which the split leaves unchanged. The same replay as the page's (`holdings`), so that the
/// record and the numbers agree. Nothing when the decision moves no share.
pub(crate) fn split_rescale(
    entries: &[PortfolioEntryLine],
    accounts: &[BankAccountLine],
    security: Uuid,
    date: Date,
    before: &[FeedSplit],
    after: &[FeedSplit],
) -> Vec<steadyinvest_store::RescaledHolding> {
    let standing = standing_entries(entries);
    // The entries before the later of the dates that the decision moves: a date advanced from
    // 20.03 to 16.03 moves a buy of 18.03 too (M1 of the review of #375).
    let moved = before
        .iter()
        .filter(|s| !after.contains(s))
        .chain(after.iter().filter(|s| !before.contains(s)))
        .map(|s| s.date)
        .max();
    let until = moved.map_or(date, |d| d.max(date));
    let mut by_currency: BTreeMap<String, Vec<Trade>> = BTreeMap::new();
    for (currency, trade) in standing_trades(&standing, accounts) {
        if trade.security == security && trade.date < until {
            by_currency.entry(currency).or_default().push(trade);
        }
    }
    // Both on the shares of now, as the page reads them before and after the decision: a keep, a
    // corrected ratio or a moved date then records only what moved.
    let before = HashMap::from([(security, before.to_vec())]);
    let after = HashMap::from([(security, after.to_vec())]);
    let mut lines = Vec::new();
    for (currency, trades) in &by_currency {
        let was = holdings::holdings(trades, &before);
        let is = holdings::holdings(trades, &after);
        for (key, h) in &was {
            let Some(new) = is.get(key) else { continue };
            if h.quantity <= Decimal::ZERO || new.not_calculated || new.quantity == h.quantity {
                continue;
            }
            lines.push(steadyinvest_store::RescaledHolding {
                account: key.0,
                quote_currency: currency.clone(),
                quantity_before: h.quantity.normalize(),
                quantity_after: new.quantity.normalize(),
                average_before: h.average.normalize(),
                average_after: new.average.normalize(),
                cost_chf: h.cost_chf.normalize(),
            });
        }
    }
    lines
}

/// PURE (E05-REQ-63): the net dividends of each security, in CHF, to the cent: the settled amount
/// of each dividend that stands, for a bank account in CHF, else at the rate to CHF that the
/// dividend keeps from its pay date; each rounded to the cent, then summed.
pub(crate) fn dividends_chf(
    entries: &[PortfolioEntryLine],
    accounts: &[BankAccountLine],
) -> HashMap<Uuid, Decimal> {
    let reversed: HashSet<Uuid> = entries.iter().filter_map(|e| e.reverses).collect();
    let currency: HashMap<Uuid, &str> = accounts
        .iter()
        .map(|a| (a.id, a.currency.as_str()))
        .collect();
    let mut found: HashMap<Uuid, Decimal> = HashMap::new();
    for e in entries {
        if e.kind != "dividend" || reversed.contains(&e.id) {
            continue;
        }
        let (Some(income), Some(account), Some(amount)) = (&e.income, e.account, e.amount) else {
            continue;
        };
        let Some(security) = income.security else {
            continue;
        };
        let factor = if currency.get(&account).copied() == Some(CHF) {
            Some(Decimal::ONE)
        } else {
            income.rate.map(|r| r.rate)
        };
        let Some(chf) = factor.and_then(|f| convert(amount, f)) else {
            continue;
        };
        let chf = valuation::cents(chf);
        let sum = found
            .entry(security)
            .or_insert(Decimal::new(0, CASH_DECIMALS));
        *sum = sum.saturating_add(chf);
    }
    found
}

/// E05-REQ-38, 39, 84 — the securities held, summed over the bank accounts, by symbol, on the
/// shares of `on` (of now for the page) through the splits in use of `market` dated on or before
/// it.
fn holdings_of(
    entries: &[PortfolioEntryLine],
    accounts: &[BankAccountLine],
    market: &Market,
    on: Option<Date>,
) -> Vec<HoldingView> {
    let splits = &market.open(on);
    let in_use = market.splits_on(on);
    // Each quote currency apart: an average cost never mixes two, and a check keeps the shares of
    // a security in one at the end of each day (E05-REQ-33).
    let mut by_currency: BTreeMap<String, Vec<Trade>> = BTreeMap::new();
    for (currency, trade) in standing_trades(entries, accounts) {
        by_currency.entry(currency).or_default().push(trade);
    }
    let mut by_account = BTreeMap::new();
    for (currency, trades) in &by_currency {
        for ((account, security), h) in holdings::holdings(trades, &in_use) {
            by_account.insert((account, security, currency.clone()), h);
        }
    }
    let mut securities: BTreeMap<(String, String), TradeSecurity> = BTreeMap::new();
    for e in entries {
        if let Some(t) = &e.trade {
            securities
                .entry((t.symbol.clone(), t.quote_currency.clone()))
                .or_insert_with(|| TradeSecurity {
                    id: t.security,
                    symbol: t.symbol.clone(),
                    company: t.company.clone(),
                    quote_currency: t.quote_currency.clone(),
                });
        }
    }
    let mut found = Vec::new();
    for security in securities.into_values() {
        let mut quantity = Decimal::ZERO;
        let mut cost = Decimal::ZERO;
        let mut cost_chf = Decimal::ZERO;
        let mut held = Vec::new();
        let mut negative_day: Option<Date> = None;
        let mut not_calculated = false;
        for a in accounts {
            let key = (a.id, security.id, security.quote_currency.clone());
            let Some(h) = by_account.get(&key) else {
                continue;
            };
            if let Some(day) = h.negative_day {
                negative_day = Some(negative_day.map_or(day, |d| d.min(day)));
            }
            not_calculated |= h.not_calculated;
            if h.quantity <= Decimal::ZERO {
                continue;
            }
            // Checked: a sum out of range leaves the holding out of the sums rather than fail the
            // page; the checks of an entry keep every value far below that range.
            let (Some(q), Some(c), Some(c_chf)) = (
                quantity.checked_add(h.quantity),
                cost.checked_add(h.cost),
                cost_chf.checked_add(h.cost_chf),
            ) else {
                continue;
            };
            (quantity, cost, cost_chf) = (q, c, c_chf);
            held.push((a.id, h.quantity));
        }
        // A holding that went below zero, or that is not calculated, is shown, marked, even when
        // nothing is left of it.
        if quantity <= Decimal::ZERO && negative_day.is_none() && !not_calculated {
            continue;
        }
        let average = cost.checked_div(quantity).unwrap_or_default();
        let mut cost_chf = cost_chf.round_dp_with_strategy(CASH_DECIMALS, DISPLAY_ROUNDING);
        cost_chf.rescale(CASH_DECIMALS);
        found.push(HoldingView {
            open_splits: splits
                .iter()
                .filter(|s| s.symbol == security.symbol)
                .cloned()
                .collect(),
            security,
            quantity,
            average,
            cost: valuation::cents(cost),
            cost_chf,
            accounts: held,
            dividends_chf: None,
            close: None,
            rate: None,
            rate_stale: false,
            value: None,
            value_chf: None,
            gain: None,
            gain_chf: None,
            weight: None,
            provisional: None,
            negative_day,
            not_calculated,
            zone: None,
            zone_price: None,
            stop: None,
        });
    }
    found
}

/// E05-REQ-48, 49, 55 — the weights of the holdings and of the cash in the portfolio's value in
/// CHF, cash included (owner, Q12), the totals, and the holdings by weight, highest first; a
/// holding without a value last, by symbol.
fn weigh(
    holdings: &mut [HoldingView],
    cash_chf: Decimal,
    has_accounts: bool,
    incomplete: &mut Vec<Incomplete>,
) -> Totals {
    let mut totals = Totals::default();
    // The portfolio's value, cash first, so that a sum out of range names its holding.
    let mut whole = cash_chf;
    for h in holdings.iter_mut() {
        // Checked: a sum out of range leaves the holding out and names it, never fails the page.
        let sums = (|| {
            let cost = totals.cost_chf.checked_add(h.cost_chf)?;
            let valued = match (h.value_chf, h.gain_chf) {
                (Some(value), Some(gain)) => Some((
                    totals.holdings_value_chf.checked_add(value)?,
                    totals.valued_cost_chf.checked_add(h.cost_chf)?,
                    totals.gain_chf.checked_add(gain)?,
                    whole.checked_add(value)?,
                )),
                _ => None,
            };
            Some((cost, valued))
        })();
        match sums {
            Some((cost, valued)) => {
                totals.cost_chf = cost;
                if let Some((value, valued_cost, gain, all)) = valued {
                    totals.holdings_value_chf = value;
                    totals.valued_cost_chf = valued_cost;
                    totals.gain_chf = gain;
                    whole = all;
                }
            }
            None => {
                h.value_chf = None;
                h.gain_chf = None;
                let cause = Incomplete::NotCalculated {
                    symbol: h.security.symbol.clone(),
                };
                if !incomplete.contains(&cause) {
                    incomplete.push(cause);
                }
            }
        }
    }
    totals.value_chf = whole;
    if totals.value_chf <= Decimal::ZERO
        && (holdings.iter().any(|h| h.value_chf.is_some()) || !cash_chf.is_zero())
    {
        incomplete.push(Incomplete::NoWeight);
    }
    for h in holdings.iter_mut() {
        h.weight = h
            .value_chf
            .and_then(|v| valuation::weight(v, totals.value_chf));
    }
    if has_accounts {
        totals.cash_weight = valuation::weight(cash_chf, totals.value_chf);
    }
    holdings.sort_by(|a, b| {
        b.weight
            .is_some()
            .cmp(&a.weight.is_some())
            .then(b.weight.cmp(&a.weight))
            .then_with(|| a.security.symbol.cmp(&b.security.symbol))
            .then_with(|| a.security.quote_currency.cmp(&b.security.quote_currency))
    });
    totals
}

/// The securities that the entries name, by symbol.
fn traded_symbols(entries: &[PortfolioEntryLine]) -> BTreeMap<String, Uuid> {
    let mut symbols = BTreeMap::new();
    for t in entries.iter().filter_map(|e| e.trade.as_ref()) {
        symbols.insert(t.symbol.clone(), t.security);
    }
    symbols
}

/// What the valuation reads besides the entries (E05-REQ-46, 94): the closes of each security,
/// oldest session first (the provider's only, or the typed prices of a security that has none);
/// the rates to CHF of each currency, oldest session first; the splits in use of each symbol,
/// oldest first; and the open splits. Read once from the store; every value is then computed from
/// it, for today and for each point of the chart (AD-12: reproducible).
#[derive(Debug, Clone, Default)]
pub(crate) struct Market {
    pub closes: HashMap<Uuid, Vec<steadyinvest_store::Fact>>,
    /// When a close of the provider was first stored, by security and session: its first
    /// revision (E05-REQ-69; the start of a trailing stop).
    pub first_seen: HashMap<Uuid, HashMap<String, Timestamp>>,
    pub rates: HashMap<String, Vec<StoredRate>>,
    /// By security.
    pub in_use: HashMap<Uuid, Vec<FeedSplit>>,
    pub open: Vec<OpenSplit>,
}

/// A day as the period of a close reads it, `2026-12-22`, written into `buffer` without an
/// allocation. A year before 0, which no close has, gives an empty key, before every period, as
/// its text `-0001-…` would order.
fn day_key(day: Date, buffer: &mut [u8; 10]) -> &[u8] {
    use std::io::Write;
    let mut out = &mut buffer[..];
    if day.year() < 0
        || write!(out, "{:04}-{:02}-{:02}", day.year(), day.month(), day.day()).is_err()
    {
        return b"";
    }
    &buffer[..]
}

impl Market {
    /// The latest close of a security, of `on` or before; the latest of all for the page (`None`).
    pub(crate) fn close(
        &self,
        security: Uuid,
        on: Option<Date>,
    ) -> Option<steadyinvest_store::Fact> {
        let closes = self.closes.get(&security)?;
        match on {
            None => closes.last().cloned(),
            Some(day) => {
                // The closes are oldest first, their periods `2026-12-22`, which order as the days
                // do: a binary search for the last one on or before the day, for each point of the
                // chart reads every holding's close.
                let mut key = [0u8; 10];
                let key = day_key(day, &mut key);
                let end = closes.partition_point(|c| c.period.as_bytes() <= key);
                end.checked_sub(1).map(|i| closes[i].clone())
            }
        }
    }

    /// The latest rate to CHF of a currency, of `on` or before; the latest of all for the page.
    pub(crate) fn rate(&self, currency: &str, on: Option<Date>) -> Option<StoredRate> {
        let rates = self.rates.get(currency)?;
        match on {
            None => rates.last().cloned(),
            // Oldest session first: a binary search, as for the closes.
            Some(day) => rates
                .partition_point(|r| r.session <= day)
                .checked_sub(1)
                .map(|i| rates[i].clone()),
        }
    }

    /// E05-REQ-35 — the rate of a day, or of the latest session at most 7 days before it.
    pub(crate) fn rate_near(&self, currency: &str, day: Date) -> Option<StoredRate> {
        let earliest = day.checked_sub(jiff::Span::new().days(7)).unwrap_or(day);
        self.rate(currency, Some(day))
            .filter(|r| r.session >= earliest)
    }

    /// The splits in use of a security that rebase the shares of `on`: those dated on or before
    /// it; all of them for the page.
    pub(crate) fn in_use(&self, security: Uuid, on: Option<Date>) -> Vec<FeedSplit> {
        self.in_use
            .get(&security)
            .map(|splits| {
                splits
                    .iter()
                    .filter(|s| on.is_none_or(|day| s.date <= day))
                    .cloned()
                    .collect()
            })
            .unwrap_or_default()
    }

    /// The splits in use of every security that rebase the shares of `on`, by security.
    pub(crate) fn splits_on(&self, on: Option<Date>) -> HashMap<Uuid, Vec<FeedSplit>> {
        self.in_use
            .keys()
            .map(|security| (*security, self.in_use(*security, on)))
            .collect()
    }

    /// The open splits that concern `on` (E05-REQ-97): those dated on or before it; all of them for
    /// the page, as story 4 reads them.
    fn open(&self, on: Option<Date>) -> Vec<OpenSplit> {
        self.open
            .iter()
            .filter(|s| on.is_none_or(|day| s.split.date <= day))
            .cloned()
            .collect()
    }
}

/// PURE: the entries that stand, oldest first: every entry but a reversal and an entry that a
/// reversal took back, so that a correction counts from the date of its replacement and a
/// cancelled entry nowhere (E05-REQ-94: "as they stand now"). The entries dated on or before a
/// day are then a prefix of them.
pub(crate) fn standing_entries(entries: &[PortfolioEntryLine]) -> Vec<PortfolioEntryLine> {
    let reversed: HashSet<Uuid> = entries.iter().filter_map(|e| e.reverses).collect();
    let mut standing: Vec<PortfolioEntryLine> = entries
        .iter()
        .filter(|e| e.reverses.is_none() && !reversed.contains(&e.id) && e.date.is_some())
        .cloned()
        .collect();
    standing.sort_by_key(|e| (e.date, e.number));
    standing
}

/// PURE: the prefix of the standing entries dated on or before `day`.
pub(crate) fn dated_until(standing: &[PortfolioEntryLine], day: Date) -> &[PortfolioEntryLine] {
    let end = standing.partition_point(|e| e.date.is_some_and(|d| d <= day));
    &standing[..end]
}

/// What the valuation found: the holdings with their values, the bank accounts with their cash,
/// the totals and the causes that make them incomplete.
#[derive(Debug, Clone)]
pub(crate) struct Valued {
    pub holdings: Vec<HoldingView>,
    pub accounts: Vec<AccountView>,
    pub total_chf: Decimal,
    pub left_out: Vec<String>,
    pub totals: Totals,
    pub incomplete: Vec<Incomplete>,
}

/// PURE (E05-REQ-46 to 52, 81, 90, 94, 96, 97): the holdings, the cash and the totals in CHF of the
/// standing entries `standing`, as of `on`: `None` for the Portfolio page, which reads the latest
/// close, rate and split of all; a day for a point of the chart, which reads the entries dated on
/// or before it (`standing` is that prefix) and the closes, rates and splits of that day or
/// before. `day` is the day the stale rules count from: today for the page, the point's day for a
/// point. The one computation of the page's totals and of every point (story 9).
pub(crate) fn valued(
    standing: &[PortfolioEntryLine],
    accounts: &[BankAccountLine],
    market: &Market,
    day: Date,
    on: Option<Date>,
) -> Valued {
    let mut holdings = holdings_of(standing, accounts, market, on);
    let mut incomplete = value_holdings(&mut holdings, market, day, on);
    // The currencies without a rate, or with a stale one, and what they leave out.
    let mut rate_causes: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for h in &holdings {
        if h.security.quote_currency != CHF && (h.rate.is_none() || h.rate_stale) {
            rate_causes
                .entry(h.security.quote_currency.clone())
                .or_default()
                .push(h.security.symbol.clone());
        }
    }
    let moves = movements(standing);
    let mut total_chf = Decimal::ZERO;
    let mut left_out = Vec::new();
    let mut views = Vec::with_capacity(accounts.len());
    for line in accounts {
        let mut cash = cash_of(line.id, &moves);
        cash.rescale(CASH_DECIMALS);
        let rate = market.rate(&line.currency, on);
        let factor = if line.currency == CHF {
            Some(Decimal::ONE)
        } else {
            rate.as_ref().map(|r| r.rate)
        };
        let cash_chf = factor
            .and_then(|f| convert(cash, f))
            .map(|v| v.round_dp_with_strategy(CASH_DECIMALS, DISPLAY_ROUNDING));
        // A bank account without cash needs no rate: it leaves nothing out (lead decision
        // 2026-12-22); its line still says « no rate ».
        match cash_chf {
            Some(chf) => total_chf += chf,
            None if cash.is_zero() => {}
            None => left_out.push(line.name().to_string()),
        }
        // E05-REQ-51, 52 — a bank account with cash, without a rate or with a stale one.
        if line.currency != CHF
            && !cash.is_zero()
            && rate
                .as_ref()
                .is_none_or(|r| session_is_stale(&r.session.to_string(), day))
        {
            rate_causes
                .entry(line.currency.clone())
                .or_default()
                .push(line.name().to_string());
        }
        views.push(AccountView {
            negative: negative_span(line.id, &moves),
            rate: (line.currency != CHF).then_some(rate).flatten(),
            line: line.clone(),
            cash,
            cash_chf,
        });
    }
    for (currency, of) in rate_causes {
        incomplete.push(match market.rate(&currency, on) {
            Some(r) => Incomplete::StaleRate {
                currency,
                session: r.session,
                of,
            },
            None => Incomplete::NoRate { currency, of },
        });
    }
    let totals = weigh(&mut holdings, total_chf, !views.is_empty(), &mut incomplete);
    Valued {
        holdings,
        accounts: views,
        total_chf,
        left_out,
        totals,
        incomplete,
    }
}

/// PURE (E05-REQ-46, 47, 50, 81, 96, 97): each holding's close on the shares of `on` (of now for
/// the page), its rate to CHF, its value and gain, and whether it is provisional. Gives the causes
/// of the holdings that make the totals incomplete, but those of the rates.
fn value_holdings(
    holdings: &mut [HoldingView],
    market: &Market,
    day: Date,
    on: Option<Date>,
) -> Vec<Incomplete> {
    let mut causes = Vec::new();
    for h in holdings.iter_mut() {
        let symbol = h.security.symbol.clone();
        let quote = h.security.quote_currency.clone();
        let in_use = market.in_use(h.security.id, on);
        // A close that does not fit on the shares of now is not calculable: named as such, the
        // log says why.
        let fact = match price_on_new_shares(market.close(h.security.id, on), &in_use) {
            Ok(fact) => fact.ok_or(false),
            Err(why) => {
                tracing::error!(%symbol, ?why, "the close of a holding does not read");
                Err(true)
            }
        };
        match fact {
            Err(false) => causes.push(Incomplete::NoPrice {
                symbol: symbol.clone(),
            }),
            Err(true) => causes.push(Incomplete::NotCalculated {
                symbol: symbol.clone(),
            }),
            Ok(fact) => match (
                valuation::close_in(fact.value, &fact.currency, &quote),
                Date::strptime("%Y-%m-%d", &fact.period),
            ) {
                (Some(close), Ok(session)) => {
                    let stale = session_is_stale(&fact.period, day);
                    if stale {
                        causes.push(Incomplete::StalePrice {
                            symbol: symbol.clone(),
                            session,
                        });
                    }
                    h.close = Some(HeldClose {
                        close,
                        session,
                        stale,
                        typed_by: (fact.provider == steadyinvest_store::TYPED)
                            .then(|| fact.author.clone().unwrap_or_default()),
                    });
                }
                (None, _) => causes.push(Incomplete::PriceCurrency {
                    symbol: symbol.clone(),
                    currency: fact.currency.clone(),
                }),
                (_, Err(_)) => causes.push(Incomplete::NotCalculated {
                    symbol: symbol.clone(),
                }),
            },
        }
        let factor = if quote == CHF {
            Some(Decimal::ONE)
        } else {
            h.rate = market.rate(&quote, on);
            h.rate_stale = h
                .rate
                .as_ref()
                .is_some_and(|r| session_is_stale(&r.session.to_string(), day));
            h.rate.as_ref().map(|r| r.rate)
        };
        // E05-REQ-81 — a waiting split: the quantity and the close may be on two bases of
        // shares, so the holding has no value, gain or weight until it is decided, and the totals
        // leave it out (lead decision 2026-12-22); its cost stays in the cost of the holdings. A
        // split in use moves the quantity and the close alike (E05-REQ-84).
        h.provisional = h
            .open_splits
            .iter()
            .any(OpenSplit::suspends)
            .then_some("split_waiting");
        if let Some(why) = h.provisional {
            causes.push(Incomplete::Provisional {
                symbol: symbol.clone(),
                why,
            });
        }
        // A day below zero: the quantity does not hold, no value until the entries are
        // corrected (lead decision 2026-12-23).
        if let Some(date) = h.negative_day {
            causes.push(Incomplete::NegativeDay {
                symbol: symbol.clone(),
                date,
            });
        }
        // A quantity out of range through its splits: never a cost of 0 read as a value.
        if h.not_calculated {
            tracing::error!(%symbol, "the quantity of a holding is out of range");
            causes.push(Incomplete::NotCalculated {
                symbol: symbol.clone(),
            });
        }
        // The value and the gain in the quote currency need the close only; in CHF, the rate
        // too (E05-REQ-46, 47).
        if let (Some(close), None, None, false) =
            (&h.close, h.provisional, h.negative_day, h.not_calculated)
        {
            let quote = valuation::market_value(h.quantity, close.close, Decimal::ONE);
            let chf = factor.map(|f| valuation::market_value(h.quantity, close.close, f));
            match (quote, chf) {
                (Some((value, _)), chf) if !matches!(chf, Some(None)) => {
                    h.value = Some(value);
                    h.gain = value.checked_sub(h.cost);
                    if let Some(Some((_, value_chf))) = chf {
                        h.gain_chf = value_chf.checked_sub(h.cost_chf);
                        h.value_chf = h.gain_chf.map(|_| value_chf);
                    }
                }
                _ => {}
            }
            // A value out of range is no value: named, never left out in silence.
            if h.value.is_none() || (factor.is_some() && h.value_chf.is_none()) {
                tracing::error!(%symbol, "the value of a holding is out of range");
                causes.push(Incomplete::NotCalculated {
                    symbol: symbol.clone(),
                });
            }
        }
    }
    // Each cause once, in the order found.
    let mut seen = std::collections::BTreeSet::new();
    causes.retain(|c| seen.insert(c.clone()));
    causes
}

fn outcome(found: PortfolioOutcome) -> Result<Recorded, Refusal> {
    match found {
        PortfolioOutcome::Done(recorded) | PortfolioOutcome::Repeated(recorded) => Ok(recorded),
        PortfolioOutcome::KeyUsed => Err(Refusal::CommandKeyUsed),
        PortfolioOutcome::NameTaken => Err(Refusal::BankAccountNameTaken),
        PortfolioOutcome::UnknownAccount => Err(Refusal::UnknownBankAccount),
        PortfolioOutcome::UnknownEntry => Err(Refusal::UnknownEntry),
        PortfolioOutcome::AlreadyReversed { by, at, corrected } => Err(Refusal::AlreadyReversed {
            by,
            at: at.to_string(),
            corrected,
        }),
        PortfolioOutcome::KindDiffers => Err(Refusal::EntryKindDiffers),
        PortfolioOutcome::MoreThanHeld { date, held } => Err(Refusal::MoreThanHeld {
            on: date.to_string(),
            held: held.normalize().to_string(),
        }),
        PortfolioOutcome::MoreThanHeldWhileSplitWaits { date, held, split } => {
            let (new, old) = crate::splits::shares(&split);
            Err(Refusal::MoreThanHeldSplitWaiting {
                on: date.to_string(),
                held: held.normalize().to_string(),
                split_date: split.date.to_string(),
                ratio: format!("{new}:{old}"),
            })
        }
        PortfolioOutcome::CurrenciesMixed { date, currencies } => {
            Err(Refusal::QuoteCurrenciesMixed {
                on: date.to_string(),
                currencies: currencies.join(", "),
            })
        }
        PortfolioOutcome::NotHeld { symbol, date } => Err(Refusal::NotHeld {
            symbol,
            on: date.to_string(),
        }),
        PortfolioOutcome::NotADividend => Err(Refusal::UnknownDividend),
        PortfolioOutcome::PurchaseNeeded { symbol, date } => Err(Refusal::PurchaseNeeded {
            symbol,
            on: date.to_string(),
        }),
        PortfolioOutcome::RefundNamesIt { number } => Err(Refusal::DividendRefunded { number }),
        PortfolioOutcome::NotHeldNow => Err(Refusal::NotHeldNow),
        PortfolioOutcome::StopNotReversible => Err(Refusal::StopNotReversible),
        PortfolioOutcome::Changed => Err(Refusal::Internal(
            "the portfolio changed during the command".to_string(),
        )),
        PortfolioOutcome::StudyArchived { symbols } => Err(Refusal::StudyArchivedConfirm {
            symbols: symbols.join(", "),
        }),
    }
}

impl Services {
    async fn named_members(&self) -> Result<Vec<NamedMember>, Refusal> {
        Ok(self
            .store
            .members()
            .await?
            .into_iter()
            .map(|(m, closed)| NamedMember {
                id: m.id,
                name: m.name,
                closed: closed.is_some(),
            })
            .collect())
    }

    async fn context(&self) -> Result<Context, Refusal> {
        Ok(Context {
            accounts: self.store.bank_accounts().await?,
            members: self.named_members().await?,
            today: self.today().await?,
        })
    }

    /// An entry of any kind, checked: a buy or a sell reads its security and its rate.
    async fn checked_entry(
        &self,
        context: &Context,
        request: &CashRequest,
        kept: Option<Kept>,
    ) -> Result<PortfolioEntry, Refusal> {
        match request.kind.as_str() {
            "buy" | "sell" => Ok(PortfolioEntry::Trade(
                self.checked_trade(context, request, kept).await?,
            )),
            "opening_holding" => Ok(PortfolioEntry::Opening(
                self.checked_opening(context, request, kept).await?,
            )),
            "dividend" | "fee" | "other_income" => Ok(PortfolioEntry::Income(
                self.checked_income(context, request, kept).await?,
            )),
            _ => context.checked(request).map(PortfolioEntry::Cash),
        }
    }

    /// The security that a trade names (E05-REQ-28).
    async fn traded(&self, symbol: Option<&str>) -> Result<TradeSecurity, Refusal> {
        let symbol = checked_ticker(given(symbol).ok_or(Refusal::UnknownSecurity)?)
            .map_err(|_| Refusal::UnknownSecurity)?;
        self.store
            .trade_security(&symbol)
            .await?
            .map(main_unit)
            .ok_or(Refusal::UnknownSecurity)
    }

    /// E05-REQ-26 to 36 — a buy or a sell, checked, with the rate to CHF that it keeps.
    async fn checked_trade(
        &self,
        context: &Context,
        request: &CashRequest,
        kept: Option<Kept>,
    ) -> Result<TradeEntry, Refusal> {
        let kind = if request.kind == "buy" {
            TradeKind::Buy
        } else {
            TradeKind::Sell
        };
        let date = checked_date(&request.date, context.today)?;
        let account = context.account_or_only(request.bank_account)?;
        let (security, held_in) = self
            .traded_as(
                request.security.as_deref(),
                kind == TradeKind::Buy,
                kept.as_ref(),
            )
            .await?;
        if let Some(currency) = held_in {
            return Err(Refusal::QuoteCurrencyChanged { currency });
        }
        let quantity = checked_quantity(request.quantity.as_deref())?;
        let price = checked_price(request.price.as_deref())?;
        let fees = checked_fees(request.fees.as_deref())?;
        let amount = checked_amount(&request.amount)?;
        let buy = kind == TradeKind::Buy;
        let same = account.currency == security.quote_currency;
        // The settled amount must leave something for the shares: else no rate of the trade, and
        // no cost in the quote currency. The probe checks the range of the costs; its rate to CHF
        // is set below.
        let probe = Trade {
            account: account.id,
            security: security.id,
            date,
            number: 0,
            buy,
            quantity,
            price,
            fees,
            settled: amount,
            same_currency: same,
            rate_chf: Decimal::ONE,
            opening: None,
        };
        let rate_of_trade = holdings::trade_rate(buy, quantity, price, fees, amount, same);
        let plausible = rate_of_trade.is_some_and(holdings::plausible_rate)
            && quantity
                .checked_mul(price)
                .is_some_and(|gross| gross <= holdings::GROSS_MAX);
        if !plausible || (buy && holdings::buy_costs(&probe).is_none()) {
            return Err(Refusal::SettledTooSmall);
        }
        // In the quote currency, the settled amount is the cost or the proceeds: it must be the
        // quantity × the price plus or minus the fees, to the cent, so that the cost in the quote
        // currency and the cost in CHF tell the same amount and a typing error shows (E05-REQ-33).
        if same {
            let proposed = holdings::proposed_settled(buy, quantity, price, fees)
                .filter(|p| *p > Decimal::ZERO)
                .ok_or(Refusal::SettledTooSmall)?;
            if proposed != amount {
                return Err(Refusal::SettledDiffers {
                    proposed: proposed.to_string(),
                });
            }
        }

        let rate = self
            .rate_to_chf(account, date, given(request.rate.as_deref()), kept)
            .await?;
        Ok(TradeEntry {
            kind,
            date,
            account: account.id,
            security: security.id,
            quote_currency: security.quote_currency,
            quantity,
            price,
            fees,
            amount,
            rate,
        })
    }

    /// E05-REQ-34 to 37, 63 — the rate to CHF that a trade or a dividend keeps: none for a bank
    /// account in CHF; else the stored rate of its date, or of the latest session at most 7 days
    /// before it, or the one the member typed when none is stored. A correction that keeps the day
    /// and the bank account keeps the rate of the entry it corrects, stored or typed; a typed one
    /// may be typed again.
    async fn rate_to_chf(
        &self,
        account: &BankAccountLine,
        date: Date,
        typed: Option<&str>,
        kept: Option<Kept>,
    ) -> Result<Option<TradeRate>, Refusal> {
        // A correction that keeps the day and the bank account keeps the rate to CHF of the entry
        // it corrects, stored or typed; a typed one may be typed again (E05-REQ-36, 37).
        let kept = kept
            .filter(|k| k.account == account.id && k.date == date)
            .and_then(|k| k.rate);
        Ok(if account.currency == CHF {
            if typed.is_some() {
                return Err(Refusal::InvalidInput { name: "rate" });
            }
            None
        } else if let Some(k) = kept {
            // A stored rate stays: a typed one replaces only a typed one (E05-REQ-36).
            match (k.session, typed) {
                (Some(session), Some(_)) => {
                    return Err(Refusal::RateStored {
                        rate: k.rate.normalize().to_string(),
                        session: session.to_string(),
                    });
                }
                (None, Some(typed)) => Some(TradeRate {
                    rate: checked_rate(typed)?,
                    session: None,
                }),
                (_, None) => Some(k),
            }
        } else {
            match (self.store.rate_on(&account.currency, date).await?, typed) {
                (Some(stored), None) => Some(TradeRate {
                    rate: stored.rate,
                    session: Some(stored.session),
                }),
                (Some(stored), Some(_)) => {
                    return Err(Refusal::RateStored {
                        rate: stored.rate.to_string(),
                        session: stored.session.to_string(),
                    });
                }
                (None, Some(typed)) => Some(TradeRate {
                    rate: checked_rate(typed)?,
                    session: None,
                }),
                (None, None) => {
                    return Err(Refusal::RateNeeded {
                        currency: account.currency.clone(),
                        date: date.to_string(),
                    });
                }
            }
        })
    }

    /// E05-REQ-42, 45 — an opening holding, checked: a known security in the quote currency its
    /// shares are held in (E05-REQ-28, 33), a date not after today, a quantity as a trade's, and
    /// its two costs above zero, in cents; in CHF both costs are one amount.
    async fn checked_opening(
        &self,
        context: &Context,
        request: &CashRequest,
        kept: Option<Kept>,
    ) -> Result<OpeningHolding, Refusal> {
        // No cash moves: a settled amount, a price, fees or a rate would be dropped unseen.
        for (name, field) in [
            ("amount", Some(request.amount.as_str())),
            ("price", request.price.as_deref()),
            ("fees", request.fees.as_deref()),
            ("rate", request.rate.as_deref()),
        ] {
            if given(field).is_some() {
                return Err(Refusal::InvalidInput { name });
            }
        }
        let date = checked_date(&request.date, context.today)?;
        let account = context.account_or_only(request.bank_account)?;
        // It adds shares as a buy does: refused while shares in a former quote currency are held.
        let (security, held_in) = self
            .traded_as(request.security.as_deref(), true, kept.as_ref())
            .await?;
        if let Some(currency) = held_in {
            return Err(Refusal::QuoteCurrencyChanged { currency });
        }
        let quantity = checked_quantity(request.quantity.as_deref())?;
        let cost = checked_cost(request.cost.as_deref())?;
        // Quoted in CHF, both costs are one amount: the form sends it once, and the server, not
        // the form's preview, decides that it is the cost in CHF too.
        let cost_chf = match (
            given(request.cost_chf.as_deref()),
            security.quote_currency == CHF,
        ) {
            (None, true) => cost,
            (typed, _) => checked_cost(typed)?,
        };
        if security.quote_currency == CHF && cost != cost_chf {
            return Err(Refusal::OpeningCostsDiffer);
        }
        Ok(OpeningHolding {
            date,
            account: account.id,
            security: security.id,
            quote_currency: security.quote_currency,
            quantity,
            cost,
            cost_chf,
        })
    }

    /// E05-REQ-56 to 59, 64 to 66 — a dividend, a fee or other income, checked. A dividend names a
    /// known security (its currency is the quote currency unless the statement says another), its
    /// gross amount and the tax withheld as typed, the country that withheld it, an optional
    /// ex-dividend date not after its pay date, and its settled amount with the rate to CHF of the
    /// pay date; whether the bank account held the security before is checked under the lock of
    /// the portfolio (E05-REQ-60, 61). A fee and other income say what they are for; other income
    /// marked as a withholding refund names its country and, optionally, the dividend it refunds.
    async fn checked_income(
        &self,
        context: &Context,
        request: &CashRequest,
        kept: Option<Kept>,
    ) -> Result<IncomeEntry, Refusal> {
        let kind = match request.kind.as_str() {
            "dividend" => IncomeKind::Dividend,
            "fee" => IncomeKind::Fee,
            _ => IncomeKind::OtherIncome,
        };
        let dividend = kind == IncomeKind::Dividend;
        let refund = kind == IncomeKind::OtherIncome && request.refund;
        // No field is dropped unseen: those of another kind are refused.
        let mut foreign = vec![
            ("quantity", request.quantity.as_deref()),
            ("price", request.price.as_deref()),
            ("fees", request.fees.as_deref()),
            ("cost", request.cost.as_deref()),
            ("cost_chf", request.cost_chf.as_deref()),
            ("to_amount", request.to_amount.as_deref()),
        ];
        if dividend {
            foreign.push(("description", request.description.as_deref()));
        } else {
            foreign.extend([
                ("security", request.security.as_deref()),
                ("currency", request.currency.as_deref()),
                ("gross", request.gross.as_deref()),
                ("withheld", request.withheld.as_deref()),
                ("ex_date", request.ex_date.as_deref()),
                ("rate", request.rate.as_deref()),
            ]);
        }
        if !dividend && !refund {
            foreign.push(("country", request.country.as_deref()));
        }
        for (name, field) in foreign {
            if given(field).is_some() {
                return Err(Refusal::InvalidInput { name });
            }
        }
        if request.to_bank_account.is_some() {
            return Err(Refusal::InvalidInput {
                name: "to_bank_account",
            });
        }
        if request.member.is_some() {
            return Err(Refusal::InvalidInput { name: "member" });
        }
        if (request.refund && kind != IncomeKind::OtherIncome)
            || (request.refunds.is_some() && !refund)
        {
            return Err(Refusal::InvalidInput { name: "refund" });
        }
        let date = checked_date(&request.date, context.today)?;
        let account = context.account_or_only(request.bank_account)?;
        let amount = checked_amount(&request.amount)?;
        if !dividend {
            return Ok(IncomeEntry {
                kind,
                date,
                account: account.id,
                amount,
                rate: None,
                dividend: None,
                description: Some(checked_description(request.description.as_deref())?),
                refund: if refund {
                    Some(Refund {
                        country: checked_country(request.country.as_deref())?,
                        dividend: request.refunds,
                    })
                } else {
                    None
                },
            });
        }
        let security = self.traded(request.security.as_deref()).await?;
        let currency = match given(request.currency.as_deref()) {
            None => security.quote_currency.clone(),
            Some(c) => checked_currency(c).map_err(|_| Refusal::InvalidCurrency)?,
        };
        let gross = checked_gross(request.gross.as_deref())?;
        let withheld = checked_withheld(request.withheld.as_deref(), gross)?;
        // E05-REQ-57 — in the dividend's own currency the bank credits at most the gross amount
        // less the tax withheld: its charges can only lower it (lead decision 2026-12-22).
        let net = gross - withheld;
        if account.currency == currency && amount > net {
            return Err(Refusal::SettledAboveNet {
                max: crate::valuation::cents(net).to_string(),
            });
        }
        let country = checked_country(request.country.as_deref())?;
        let ex_date = match given(request.ex_date.as_deref()) {
            None => None,
            Some(text) => {
                let ex = checked_date(text, context.today)?;
                if ex > date {
                    return Err(Refusal::ExDateAfterPayDate);
                }
                Some(ex)
            }
        };
        let rate = self
            .rate_to_chf(account, date, given(request.rate.as_deref()), kept)
            .await?;
        Ok(IncomeEntry {
            kind,
            date,
            account: account.id,
            amount,
            rate,
            dividend: Some(DividendFacts {
                security: security.id,
                currency,
                gross,
                withheld,
                country,
                ex_date,
            }),
            description: None,
            refund: None,
        })
    }

    /// The rate to CHF of a trade that a correction replaces, with its day and its bank account.
    async fn kept(&self, entry: Uuid) -> Result<Option<Kept>, Refusal> {
        Ok(self
            .store
            .portfolio_entries()
            .await?
            .into_iter()
            .find(|e| e.id == entry)
            .and_then(|e| {
                // A dividend keeps its rate to CHF as a trade does (E05-REQ-63).
                let (security, quote_currency, rate) = match (e.trade, e.income) {
                    (Some(t), _) => (t.security, t.quote_currency, t.rate),
                    (None, Some(i)) => (i.security?, i.currency?, i.rate),
                    (None, None) => return None,
                };
                Some(Kept {
                    account: e.account?,
                    date: e.date?,
                    security,
                    quote_currency,
                    rate,
                })
            }))
    }

    /// E05-REQ-33 — the quote currency of shares of the security still held, when it is not the
    /// security's quote currency now: its quote currency changed while they were held.
    async fn former_quote_currency(
        &self,
        security: &TradeSecurity,
    ) -> Result<Option<String>, Refusal> {
        let entries = self.store.portfolio_entries().await?;
        let reversed: HashSet<Uuid> = entries.iter().filter_map(|e| e.reverses).collect();
        // On one basis of shares through the splits in use (E05-REQ-84): buy 10, split 2:1,
        // sell 15 holds 5.
        let splits = self
            .store
            .splits_in_use(&security.symbol, self.clock.now())
            .await?;
        // By quote currency and bank account, in units, with the day of the latest entry.
        let mut held: BTreeMap<(String, Option<Uuid>), (Decimal, Date)> = BTreeMap::new();
        for e in &entries {
            let Some(t) = e.trade.as_ref() else { continue };
            let Some(date) = e.date else { continue };
            if t.security != security.id || reversed.contains(&e.id) {
                continue;
            }
            let units = steadyinvest_store::units_per_share(&splits, Some(date))
                .and_then(|u| t.quantity.checked_mul(u))
                .unwrap_or(t.quantity);
            let q = held
                .entry((t.quote_currency.clone(), e.account))
                .or_insert((Decimal::ZERO, date));
            // A buy or an opening holding adds, a sell takes.
            q.0 = if e.kind == "sell" {
                q.0.saturating_sub(units)
            } else {
                q.0.saturating_add(units)
            };
            q.1 = q.1.max(date);
        }
        // Per bank account, a remainder smaller than 0.000001 share is none, as every reading of
        // a quantity decides it (`none_left`, lead decision 2026-12-23).
        let now = steadyinvest_store::units_per_share(&splits, None);
        Ok(held
            .into_iter()
            .find(|((c, _), (units, last))| {
                let bases = [
                    steadyinvest_store::units_per_share(&splits, Some(*last)),
                    now,
                ];
                *c != security.quote_currency
                    && *units > Decimal::ZERO
                    && !steadyinvest_store::none_left(*units, &bases)
            })
            .map(|((currency, _), _)| currency))
    }

    /// The security of a trade, in the quote currency it is traded in (E05-REQ-33): a correction
    /// of a trade of the same security keeps the one that trade was recorded in; when the quote
    /// currency changed while shares bought in the former one are held, a sell takes them in it,
    /// and a buy, refused, comes with that former currency. The store checks every change under
    /// the lock: no day ends with shares of one security in two quote currencies.
    async fn traded_as(
        &self,
        symbol: Option<&str>,
        buy: bool,
        kept: Option<&Kept>,
    ) -> Result<(TradeSecurity, Option<String>), Refusal> {
        let mut security = self.traded(symbol).await?;
        if let Some(k) = kept.filter(|k| k.security == security.id) {
            security.quote_currency.clone_from(&k.quote_currency);
            return Ok((security, None));
        }
        let mut held_in = None;
        if let Some(currency) = self.former_quote_currency(&security).await? {
            if buy {
                held_in = Some(currency);
            } else {
                security.quote_currency = currency;
            }
        }
        Ok((security, held_in))
    }

    /// E05-REQ-30, 31, 35, 36 — what the trade form shows while the member types: the settled
    /// amount it proposes, the rate the settled amount implies, the stored rate to CHF or the
    /// need to type one. A field not typed yet, or not valid yet, leaves its values out.
    pub async fn trade_preview(
        &self,
        caller: &Caller,
        request: &CashRequest,
    ) -> Result<TradePreview, Refusal> {
        caller.allowed(Permission::RecordTrades)?;
        let context = self.context().await?;
        let mut preview = TradePreview::default();
        let account = context.account_or_only(request.bank_account).ok();
        preview.account_currency = account.map(|a| a.currency.clone());
        let kept = match request.corrects {
            Some(entry) => self.kept(entry).await?,
            None => None,
        };
        let dividend = request.kind == "dividend";
        if dividend {
            // E05-REQ-58 — the country of the exchange; the gross amount less the tax withheld,
            // when the bank account holds the dividend's currency.
            preview.country = given(request.security.as_deref()).and_then(exchange_country);
            if let Ok(s) = self.traded(request.security.as_deref()).await {
                preview.quote_currency = Some(s.quote_currency.clone());
                preview.company.clone_from(&s.company);
                let currency =
                    given(request.currency.as_deref()).map_or(s.quote_currency, str::to_string);
                let gross = checked_gross(request.gross.as_deref()).ok();
                let withheld =
                    gross.and_then(|g| checked_withheld(request.withheld.as_deref(), g).ok());
                if let (Some(a), Some(g), Some(w)) = (account, gross, withheld)
                    && a.currency == currency
                {
                    preview.proposed_amount = Some(g - w).filter(|p| *p > Decimal::ZERO);
                }
            }
        }
        let traded = if dividend {
            None
        } else {
            self.traded_as(
                request.security.as_deref(),
                request.kind != "sell",
                kept.as_ref(),
            )
            .await
            .ok()
        };
        if let Some((s, held_in)) = &traded {
            preview.quote_currency = Some(s.quote_currency.clone());
            preview.company.clone_from(&s.company);
            preview.currency_held.clone_from(held_in);
            preview.open_splits = self
                .store
                .open_splits(Some(&s.symbol), self.clock.now())
                .await?;
        }
        let security = traded.and_then(|(s, held_in)| held_in.is_none().then_some(s));
        let buy = request.kind != "sell";
        let quantity = checked_quantity(request.quantity.as_deref()).ok();
        let price = checked_price(request.price.as_deref()).ok();
        let fees = checked_fees(request.fees.as_deref()).ok();
        if let (Some(a), Some(s), Some(q), Some(p), Some(f)) =
            (account, &security, quantity, price, fees)
        {
            if a.currency == s.quote_currency {
                preview.proposed_amount = holdings::proposed_settled(buy, q, p, f);
            } else if let Ok(settled) = checked_amount(&request.amount) {
                preview.implied_rate = holdings::trade_rate(buy, q, p, f, settled, false)
                    .map(|r| r.round_dp_with_strategy(4, DISPLAY_ROUNDING));
            }
        }
        // An opening holding moves no cash and keeps no rate: its cost in CHF is typed.
        if let (Some(a), Ok(date)) = (account, checked_date(&request.date, context.today))
            && a.currency != CHF
            && matches!(request.kind.as_str(), "buy" | "sell" | "dividend")
        {
            // A correction on the same day and bank account keeps the rate of the entry it
            // replaces: a stored one is shown, a typed one may be typed again.
            let kept = kept
                .filter(|k| k.account == a.id && k.date == date)
                .and_then(|k| k.rate);
            match kept {
                Some(TradeRate {
                    rate,
                    session: Some(session),
                }) => {
                    preview.rate = Some(StoredRate {
                        currency: a.currency.clone(),
                        session,
                        rate,
                    });
                }
                Some(_) => preview.rate_needed = true,
                None => {
                    preview.rate = self.store.rate_on(&a.currency, date).await?;
                    preview.rate_needed = preview.rate.is_none();
                }
            }
        }
        Ok(preview)
    }

    /// Before every change of the portfolio: the permission first, then the command key. The
    /// author, or what the key recorded before: a request sent again is answered as the first,
    /// whatever the checks would say now (E05-REQ-22).
    async fn before_change(
        &self,
        caller: &Caller,
        key: Uuid,
        code: &str,
    ) -> Result<Result<Uuid, Recorded>, Refusal> {
        let author = caller.allowed(Permission::RecordTrades)?.id;
        match self.store.portfolio_command_done(key, author, code).await? {
            Some(Ok(recorded)) => Ok(Err(recorded)),
            Some(Err(())) => Err(Refusal::CommandKeyUsed),
            None => Ok(Ok(author)),
        }
    }

    /// A checked change, in one transaction with its command key.
    async fn portfolio_write(
        &self,
        key: Uuid,
        author: Uuid,
        command: &PortfolioCommand,
        confirm_archived: bool,
    ) -> Result<Recorded, Refusal> {
        let now = self.clock.now();
        outcome(
            self.store
                .portfolio_command(key, author, command, confirm_archived, now)
                .await?,
        )
    }

    /// E05-REQ-01, 15, 16, 21, 90 — the Portfolio page, for every member; never for a key.
    pub async fn portfolio(&self, caller: &Caller) -> Result<PortfolioView, Refusal> {
        let member = caller.allowed(Permission::ReadPortfolio)?;
        let may_record = member.may(Permission::RecordTrades);
        let accounts = self.store.bank_accounts().await?;
        let entries = self.store.portfolio_entries().await?;
        let now = self.clock.now();
        let today = self.today().await?;
        let market = self.market(&entries, now).await?;
        let standing = standing_entries(&entries);
        // The page and the last point of its chart are one computation (story 9).
        let Valued {
            mut holdings,
            accounts: views,
            total_chf,
            left_out,
            totals,
            incomplete,
        } = valued(&standing, &accounts, &market, today, None);
        // E05-REQ-63 — one row per security carries its net dividends: a security still held in a
        // former quote currency has two rows, and its dividends count once.
        let dividends = dividends_chf(&standing, &accounts);
        let mut shown: HashSet<Uuid> = HashSet::new();
        for h in &mut holdings {
            if shown.insert(h.security.id) {
                h.dividends_chf = dividends.get(&h.security.id).copied();
            }
        }
        // E05-REQ-69, 73, 74 — the stops that stand, on the first row of their security.
        let stops = crate::stops::stops(&standing, &market.in_use, today);
        let mut stopped: HashSet<Uuid> = HashSet::new();
        for h in &mut holdings {
            if let Some(stop) = stops.standing.get(&h.security.id)
                && stopped.insert(h.security.id)
            {
                h.stop = Some(stop_view(h, stop, &market));
            }
        }
        self.zones(&mut holdings, today, now).await?;
        let history = crate::history::history(
            &standing,
            &accounts,
            &market,
            today,
            &totals,
            &incomplete,
            &holdings,
        );
        let members = self.named_members().await?;
        Ok(PortfolioView {
            may_record,
            today,
            accounts: views,
            total_chf,
            left_out,
            only_member: only_open(&members),
            members,
            entries,
            holdings,
            securities: self
                .store
                .trade_securities()
                .await?
                .into_iter()
                .map(main_unit)
                .collect(),
            totals,
            incomplete,
            history,
            stop_acts: stops.acts,
            split_rescales: self.store.split_rescales().await?,
        })
    }

    /// What the valuation reads besides the entries, read once for the page and every point of its
    /// chart: the closes of every security that an entry names, every stored rate to CHF, the
    /// splits in use of those securities and the open splits (E05-REQ-46, 81, 94, 98). Nothing is
    /// fetched.
    async fn market(
        &self,
        entries: &[PortfolioEntryLine],
        now: Timestamp,
    ) -> Result<Market, Refusal> {
        let symbols = traded_symbols(entries);
        let ids: Vec<Uuid> = symbols.values().copied().collect();
        let closes = self.store.price_history(&ids).await?;
        let first_seen = self.store.closes_first_seen(&ids).await?;
        let mut rates: HashMap<String, Vec<StoredRate>> = HashMap::new();
        for r in self.store.rate_history().await? {
            rates.entry(r.currency.clone()).or_default().push(r);
        }
        let in_use = self.splits_in_use_of(entries, now).await?;
        Ok(Market {
            closes,
            first_seen,
            rates,
            in_use,
            open: self.store.open_splits(None, now).await?,
        })
    }

    /// The splits in use of every security that an entry names, by security (E05-REQ-84).
    pub(crate) async fn splits_in_use_of(
        &self,
        entries: &[PortfolioEntryLine],
        now: Timestamp,
    ) -> Result<HashMap<Uuid, Vec<FeedSplit>>, Refusal> {
        let mut in_use = HashMap::new();
        for (symbol, security) in traded_symbols(entries) {
            in_use.insert(security, self.store.splits_in_use(&symbol, now).await?);
        }
        Ok(in_use)
    }

    /// E05-REQ-53 — the zone of each holding's study's latest validation, as the studies list reads
    /// it (one computation, story 3.13).
    async fn zones(
        &self,
        holdings: &mut [HoldingView],
        today: Date,
        now: Timestamp,
    ) -> Result<(), Refusal> {
        let held: HashSet<&str> = holdings
            .iter()
            .map(|h| h.security.symbol.as_str())
            .collect();
        let studies: HashMap<String, steadyinvest_store::StudyLine> = self
            .store
            .studies()
            .await?
            .into_iter()
            .filter(|l| held.contains(l.symbol.as_str()))
            .map(|l| (l.symbol.clone(), l))
            .collect();
        for h in holdings.iter_mut() {
            let symbol = h.security.symbol.clone();
            // One study that does not calculate leaves its zone empty, as on the list.
            if let Some(line) = studies.get(&symbol) {
                h.zone = match self.line_now(line, today, now).await {
                    Ok((_, price, at)) => {
                        // The zone reads the studies list's price: said when it is not the close
                        // of the value.
                        h.zone_price = price.filter(|p| {
                            at.is_some()
                                && h.close.as_ref().is_none_or(|c| {
                                    c.session.to_string() != p.session || c.typed_by != p.typed_by
                                })
                        });
                        at
                    }
                    Err(Refusal::Internal(why)) => {
                        tracing::error!(%symbol, %why, "the zone of a holding is not calculated");
                        None
                    }
                    Err(refusal) => return Err(refusal),
                };
            }
        }
        Ok(())
    }

    /// E05-REQ-02, 03, 04 — a bank account with its name, its currency and its author.
    pub async fn create_bank_account(
        &self,
        caller: &Caller,
        key: Uuid,
        name: &str,
        currency: &str,
    ) -> Result<Recorded, Refusal> {
        let author = match self
            .before_change(caller, key, "create_bank_account")
            .await?
        {
            Ok(author) => author,
            Err(done) => return Ok(done),
        };
        let (name, name_key) = checked_account_name(name)?;
        let currency = checked_currency(currency)?;
        let command = PortfolioCommand::CreateAccount {
            name,
            name_key,
            currency,
        };
        self.portfolio_write(key, author, &command, false).await
    }

    /// E05-REQ-05 — a new name, with its author; the earlier ones stay.
    pub async fn rename_bank_account(
        &self,
        caller: &Caller,
        key: Uuid,
        account: Uuid,
        name: &str,
    ) -> Result<Recorded, Refusal> {
        let author = match self
            .before_change(caller, key, "rename_bank_account")
            .await?
        {
            Ok(author) => author,
            Err(done) => return Ok(done),
        };
        let (name, name_key) = checked_account_name(name)?;
        let command = PortfolioCommand::Rename {
            account,
            name,
            name_key,
        };
        self.portfolio_write(key, author, &command, false).await
    }

    /// E05-REQ-07 to 14, 26 to 36 — a deposit, a withdrawal, a transfer, a buy or a sell.
    pub async fn record_entry(
        &self,
        caller: &Caller,
        key: Uuid,
        request: &CashRequest,
    ) -> Result<Recorded, Refusal> {
        let author = match self.before_change(caller, key, "record").await? {
            Ok(author) => author,
            Err(done) => return Ok(done),
        };
        let context = self.context().await?;
        let command = PortfolioCommand::Record(self.checked_entry(&context, request, None).await?);
        self.portfolio_write(key, author, &command, request.confirm_archived)
            .await
    }

    /// E05-REQ-17, 19, 20 — a reversal of the entry and its replacement, in one transaction; the
    /// entry stays. The replacement keeps the kind of the entry.
    pub async fn correct_entry(
        &self,
        caller: &Caller,
        key: Uuid,
        entry: Uuid,
        reason: &str,
        request: &CashRequest,
    ) -> Result<Recorded, Refusal> {
        let author = match self.before_change(caller, key, "correct").await? {
            Ok(author) => author,
            Err(done) => return Ok(done),
        };
        let reason = checked_reason(reason)?;
        let context = self.context().await?;
        let kept = self.kept(entry).await?;
        let replacement = self.checked_entry(&context, request, kept).await?;
        let command = PortfolioCommand::Correct {
            entry,
            reason,
            replacement,
        };
        self.portfolio_write(key, author, &command, request.confirm_archived)
            .await
    }

    /// E05-REQ-67, 68, 71 — a trailing stop of `percentage` set on a held security, or its
    /// percentage changed, today; the club's rule (INV-7). A change keeps the highest close.
    pub async fn set_stop(
        &self,
        caller: &Caller,
        key: Uuid,
        symbol: &str,
        percentage: &str,
    ) -> Result<Recorded, Refusal> {
        let author = match self.before_change(caller, key, "stop").await? {
            Ok(author) => author,
            Err(done) => return Ok(done),
        };
        let percentage =
            crate::stops::checked_percentage(percentage).ok_or(Refusal::InvalidStopPercentage {
                decimals: crate::stops::STOP_DECIMALS,
            })?;
        let security = self.traded(Some(symbol)).await?;
        for _ in 0..STOP_TRIES {
            let today = self.today().await?;
            let entries = self.store.portfolio_entries().await?;
            let in_use = self.splits_in_use_of(&entries, self.clock.now()).await?;
            let stops = crate::stops::stops(&standing_entries(&entries), &in_use, today);
            // M1: the entry records whether it sets a stop or changes the one standing, as the
            // member sees it now; M4: the same percentage changes nothing.
            let standing = stops.standing.get(&security.id);
            if standing.is_some_and(|s| s.percentage == percentage) {
                return Err(Refusal::NoChange);
            }
            let command = PortfolioCommand::Stop {
                security: security.id,
                date: today,
                percentage: Some(percentage),
                change: standing.is_some(),
                read_up_to: Some(entries.iter().map(|e| e.number).max().unwrap_or(0)),
            };
            let now = self.clock.now();
            match self
                .store
                .portfolio_command(key, author, &command, false, now)
                .await?
            {
                PortfolioOutcome::Changed => continue,
                found => return outcome(found),
            }
        }
        Err(Refusal::Internal(
            "the portfolio kept changing during a setting of a stop".to_string(),
        ))
    }

    /// E05-REQ-71 — the level that a percentage would give the stop of a held security: from the
    /// highest close that the standing stop keeps, or from today's close for a new one; a looser
    /// percentage lowers the level, and the form says so. Nothing is written.
    pub async fn stop_preview(
        &self,
        caller: &Caller,
        symbol: &str,
        percentage: &str,
    ) -> Result<StopPreview, Refusal> {
        caller.allowed(Permission::RecordTrades)?;
        let percentage =
            crate::stops::checked_percentage(percentage).ok_or(Refusal::InvalidStopPercentage {
                decimals: crate::stops::STOP_DECIMALS,
            })?;
        let security = self.traded(Some(symbol)).await?;
        let accounts = self.store.bank_accounts().await?;
        let entries = self.store.portfolio_entries().await?;
        let now = self.clock.now();
        let today = self.today().await?;
        let market = self.market(&entries, now).await?;
        let standing = standing_entries(&entries);
        let holdings = valued(&standing, &accounts, &market, today, None).holdings;
        let h = holdings
            .iter()
            .find(|h| h.security.id == security.id && h.close.is_some())
            .or_else(|| holdings.iter().find(|h| h.security.id == security.id))
            .ok_or(Refusal::NotHeldNow)?;
        let stops = crate::stops::stops(&standing, &market.in_use, today);
        let standing_stop = stops.standing.get(&security.id);
        let current = standing_stop.map(|stop| stop_view(h, stop, &market));
        let new = crate::stops::StandingStop {
            percentage,
            since: standing_stop.map_or(today, |s| s.since),
            changed_on: None,
            // A new stop would start from the close stored now.
            set_at: standing_stop.map_or(now, |s| s.set_at),
        };
        let shown = stop_view(h, &new, &market);
        Ok(StopPreview {
            percentage,
            highest: shown.highest,
            level: shown.level,
            current,
        })
    }

    /// E05-REQ-72 — the trailing stop of a security removed, today; refused where none stands.
    /// Whether one stands is read from the entries, and the removal is written only if no entry
    /// came since, under the lock of the portfolio; else they are read again.
    pub async fn remove_stop(
        &self,
        caller: &Caller,
        key: Uuid,
        symbol: &str,
    ) -> Result<Recorded, Refusal> {
        let author = match self.before_change(caller, key, "stop_removal").await? {
            Ok(author) => author,
            Err(done) => return Ok(done),
        };
        let security = self.traded(Some(symbol)).await?;
        for _ in 0..STOP_TRIES {
            let today = self.today().await?;
            let entries = self.store.portfolio_entries().await?;
            let in_use = self.splits_in_use_of(&entries, self.clock.now()).await?;
            let stops = crate::stops::stops(&standing_entries(&entries), &in_use, today);
            if !stops.standing.contains_key(&security.id) {
                return Err(Refusal::NoStop);
            }
            let command = PortfolioCommand::Stop {
                security: security.id,
                date: today,
                percentage: None,
                change: false,
                read_up_to: Some(entries.iter().map(|e| e.number).max().unwrap_or(0)),
            };
            let now = self.clock.now();
            match self
                .store
                .portfolio_command(key, author, &command, false, now)
                .await?
            {
                PortfolioOutcome::Changed => continue,
                found => return outcome(found),
            }
        }
        Err(Refusal::Internal(
            "the portfolio kept changing during a removal of a stop".to_string(),
        ))
    }

    /// E05-REQ-18, 19, 20 — a reversal of the entry, without a replacement; the entry stays.
    pub async fn cancel_entry(
        &self,
        caller: &Caller,
        key: Uuid,
        entry: Uuid,
        reason: &str,
    ) -> Result<Recorded, Refusal> {
        self.cancel_entry_confirmed(caller, key, entry, reason, false)
            .await
    }

    /// A cancellation with the member's confirmation that it brings back the archived study of a
    /// security whose shares it makes held again, such as the cancellation of a sell (E03-REQ-197,
    /// owner default Q-D).
    pub async fn cancel_entry_confirmed(
        &self,
        caller: &Caller,
        key: Uuid,
        entry: Uuid,
        reason: &str,
        confirm_archived: bool,
    ) -> Result<Recorded, Refusal> {
        let author = match self.before_change(caller, key, "cancel").await? {
            Ok(author) => author,
            Err(done) => return Ok(done),
        };
        let command = PortfolioCommand::Cancel {
            entry,
            reason: checked_reason(reason)?,
        };
        self.portfolio_write(key, author, &command, confirm_archived)
            .await
    }
}

fn moment(at: Timestamp) -> String {
    at.to_string()
}

/// The answer to a change: the numbers of its entries, or its bank account. A request sent again
/// gets the same one (E05-REQ-22).
pub fn recorded_json(recorded: &Recorded) -> Value {
    json!({ "entries": recorded.entries, "bank_account": recorded.bank_account })
}

/// The Portfolio page as the web application reads it: decimals as strings with their currency
/// (AD-10), days as `2026-12-22`, moments in UTC.
pub fn portfolio_json(view: &PortfolioView) -> Value {
    let names: HashMap<Uuid, &str> = view
        .accounts
        .iter()
        .map(|a| (a.line.id, a.line.name()))
        .collect();
    let currencies: HashMap<Uuid, &str> = view
        .accounts
        .iter()
        .map(|a| (a.line.id, a.line.currency.as_str()))
        .collect();
    let members: HashMap<Uuid, &str> = view
        .members
        .iter()
        .map(|m| (m.id, m.name.as_str()))
        .collect();
    let by_id: HashMap<Uuid, &PortfolioEntryLine> =
        view.entries.iter().map(|e| (e.id, e)).collect();
    let reversal_of: HashMap<Uuid, &PortfolioEntryLine> = view
        .entries
        .iter()
        .filter_map(|e| e.reverses.map(|r| (r, e)))
        .collect();
    let replacement_of: HashMap<Uuid, &PortfolioEntryLine> = view
        .entries
        .iter()
        .filter_map(|e| e.replaces.map(|r| (r, e)))
        .collect();
    let account = |id: Option<Uuid>| {
        id.map(|id| {
            json!({
                "id": id,
                "name": names.get(&id).copied().unwrap_or(""),
                "currency": currencies.get(&id).copied().unwrap_or(""),
            })
        })
    };
    // What an entry moves, and to whom; a reversal shows those of the entry it reverses.
    let money = |e: &PortfolioEntryLine| {
        json!({
            "kind": e.kind,
            "date": e.date.map(|d| d.to_string()),
            "account": account(e.account),
            "amount": e.amount.map(|a| a.to_string()),
            "to_account": account(e.to_account),
            "to_amount": e.to_amount.map(|a| a.to_string()),
            "member": e.member.map(|id| json!({
                "id": id,
                "name": members.get(&id).copied().unwrap_or(""),
            })),
            "trade": e.trade.as_ref().map(|t| json!({
                "security": { "symbol": t.symbol, "company": t.company },
                "quote_currency": t.quote_currency,
                "quantity": t.quantity.normalize().to_string(),
                "price": t.price.map(|p| p.normalize().to_string()),
                "fees": t.fees.map(|f| f.to_string()),
                "cost": t.cost.map(|c| c.to_string()),
                "cost_chf": t.cost_chf.map(|c| c.to_string()),
                "rate": t.rate.map(|r| json!({
                    "rate": r.rate.normalize().to_string(),
                    "session": r.session.map(|d| d.to_string()),
                    "typed": r.session.is_none(),
                })),
            })),
            "income": e.income.as_ref().map(|i| json!({
                "security": i.symbol.as_ref().map(|symbol| json!({
                    "symbol": symbol,
                    "company": i.company,
                })),
                "currency": i.currency,
                "gross": i.gross.map(|g| valuation::cents(g).to_string()),
                "withheld": i.withheld.map(|w| valuation::cents(w).to_string()),
                "country": i.country,
                "ex_date": i.ex_date.map(|d| d.to_string()),
                "rate": i.rate.map(|r| json!({
                    "rate": r.rate.normalize().to_string(),
                    "session": r.session.map(|d| d.to_string()),
                    "typed": r.session.is_none(),
                })),
                "description": i.description,
                "refund": i.refund,
                // A dividend corrected since: its replacement, as it stands now.
                "refunds": i.refunds.and_then(|r| {
                    let mut d = *by_id.get(&r)?;
                    while let Some(next) = replacement_of.get(&d.id) {
                        d = next;
                    }
                    Some(d)
                }).map(|d| json!({
                    "id": d.id,
                    "number": d.number,
                })),
            })),
        })
    };
    let entries: Vec<Value> = view
        .entries
        .iter()
        .map(|e| {
            let reversed = e.reverses.and_then(|r| by_id.get(&r));
            let reversal = reversal_of.get(&e.id);
            json!({
                "id": e.id,
                "number": e.number,
                "kind": e.kind,
                "money": money(reversed.copied().unwrap_or(e)),
                "author": e.author,
                "recorded_at": moment(e.recorded_at),
                "reason": e.reason,
                // A reversal: the entry it reverses, with its author, and its replacement.
                "reverses": reversed.map(|r| json!({
                    "id": r.id,
                    "number": r.number,
                    "author": r.author,
                })),
                "replacement": e.reverses
                    .and_then(|r| replacement_of.get(&r))
                    .map(|n| json!({ "id": n.id, "number": n.number })),
                // An entry corrected or cancelled: its reversal.
                "reversed_by": reversal.map(|r| json!({
                    "id": r.id,
                    "number": r.number,
                    "author": r.author,
                    "corrected": replacement_of.contains_key(&e.id),
                })),
                // A replacement: the entry it replaces.
                "replaces": e.replaces
                    .and_then(|r| by_id.get(&r))
                    .map(|r| json!({ "id": r.id, "number": r.number })),
                // A trailing stop set, changed or removed (E05-REQ-77).
                "stop": e.stop.as_ref().map(|s| json!({
                    "security": { "symbol": s.symbol, "company": s.company },
                    "percentage": s.percentage.map(percentage_text),
                    "act": view.stop_acts.get(&e.number).map(|a| a.code()),
                })),
            })
        })
        .collect();
    let accounts: Vec<Value> = view
        .accounts
        .iter()
        .map(|a| {
            json!({
                "id": a.line.id,
                "name": a.line.name(),
                "currency": a.line.currency,
                "names": a.line.names.iter().map(|n| json!({
                    "name": n.name,
                    "by": n.by,
                    "at": moment(n.at),
                })).collect::<Vec<_>>(),
                "cash": a.cash.to_string(),
                "cash_chf": a.cash_chf.map(|c| c.to_string()),
                "rate": a.rate.as_ref().map(|r| json!({
                    "rate": r.rate.to_string(),
                    "session": r.session.to_string(),
                })),
                "negative": a.negative.map(|(from, until)| json!({
                    "from": from.to_string(),
                    "until": until.map(|d| d.to_string()),
                })),
            })
        })
        .collect();
    let mut total = view.total_chf;
    total.rescale(CASH_DECIMALS);
    json!({
        "may_record": view.may_record,
        "today": view.today.to_string(),
        "accounts": accounts,
        "total_chf": total.to_string(),
        "left_out": view.left_out,
        "members": view.members.iter().map(|m| json!({
            "id": m.id,
            "name": m.name,
            "closed": m.closed,
        })).collect::<Vec<_>>(),
        "only_member": view.only_member,
        "entries": entries,
        "holdings": view.holdings.iter().map(|h| json!({
            "symbol": h.security.symbol,
            "company": h.security.company,
            "quote_currency": h.security.quote_currency,
            "quantity": h.quantity.normalize().to_string(),
            "average": average_text(h.average),
            "cost": h.cost.to_string(),
            "cost_chf": h.cost_chf.to_string(),
            // Story 4 — every value from here, none from the browser (E05-REQ-54).
            "close": h.close.as_ref().map(|c| json!({
                "close": price_text(c.close),
                "session": c.session.to_string(),
                "stale": c.stale,
                "typed_by": c.typed_by,
            })),
            "rate": h.rate.as_ref().map(|r| json!({
                "rate": r.rate.normalize().to_string(),
                "session": r.session.to_string(),
                "stale": h.rate_stale,
            })),
            "value": h.value.map(|v| v.to_string()),
            "value_chf": h.value_chf.map(|v| v.to_string()),
            "gain": h.gain.map(|g| g.to_string()),
            "gain_kind": h.gain.map(valuation::gain_kind),
            "gain_chf": h.gain_chf.map(|g| g.to_string()),
            "gain_chf_kind": h.gain_chf.map(valuation::gain_kind),
            "weight": h.weight.map(|w| w.to_string()),
            "provisional": h.provisional,
            "negative_day": h.negative_day.map(|d| d.to_string()),
            "not_calculated": h.not_calculated,
            "validated": h.zone.is_some(),
            "zone": h.zone.as_ref().map(crate::form::at_price_json),
            "zone_price": h.zone_price.as_ref().map(|p| json!({
                "session": p.session,
                "typed_by": p.typed_by,
            })),
            "dividends_chf": h.dividends_chf.map(|d| d.to_string()),
            "stop": h.stop.as_ref().map(stop_json),
            "accounts": h.accounts.iter().map(|(id, q)| json!({
                "id": id,
                "name": names.get(id).copied().unwrap_or(""),
                "quantity": q.normalize().to_string(),
            })).collect::<Vec<_>>(),
            "open_splits": open_splits_json(&h.open_splits),
        })).collect::<Vec<_>>(),
        "securities": view.securities.iter().map(|s| json!({
            "symbol": s.symbol,
            "company": s.company,
            "quote_currency": s.quote_currency,
        })).collect::<Vec<_>>(),
        "totals": json!({
            "value_chf": valuation::cents(view.totals.value_chf).to_string(),
            "holdings_value_chf": valuation::cents(view.totals.holdings_value_chf).to_string(),
            "cost_chf": valuation::cents(view.totals.cost_chf).to_string(),
            "valued_cost_chf": valuation::cents(view.totals.valued_cost_chf).to_string(),
            "gain_chf": valuation::cents(view.totals.gain_chf).to_string(),
            "gain_chf_kind": valuation::gain_kind(view.totals.gain_chf),
            "cash_chf": total.to_string(),
            "cash_weight": view.totals.cash_weight.map(|w| w.to_string()),
            "incomplete": !view.incomplete.is_empty(),
        }),
        "incomplete": view.incomplete.iter().map(incomplete_json).collect::<Vec<_>>(),
        "history": crate::history::history_json(&view.history),
        // E05-REQ-79 — what each confirmed split did to a bank account's holding.
        "split_rescales": view.split_rescales.iter().map(|r| {
            let (new, old) = crate::splits::shares(&r.split);
            json!({
                "symbol": r.symbol,
                "quote_currency": r.quote_currency,
                "date": r.split.date.to_string(),
                "new_shares": new,
                "old_shares": old,
                "by": r.by,
                "at": moment(r.at),
                "account": account(Some(r.account)),
                "quantity_before": r.quantity_before.normalize().to_string(),
                "quantity_after": r.quantity_after.normalize().to_string(),
                "average_before": average_text(r.average_before),
                "average_after": average_text(r.average_after),
                "cost_chf": valuation::cents(r.cost_chf).to_string(),
            })
        }).collect::<Vec<_>>(),
    })
}

/// A cause of an incomplete total, as the page names it (E05-REQ-52).
pub(crate) fn incomplete_json(cause: &Incomplete) -> Value {
    match cause {
        Incomplete::NoPrice { symbol } => json!({ "cause": "no_price", "symbol": symbol }),
        Incomplete::StalePrice { symbol, session } => json!({
            "cause": "stale_price",
            "symbol": symbol,
            "session": session.to_string(),
        }),
        Incomplete::PriceCurrency { symbol, currency } => json!({
            "cause": "price_currency",
            "symbol": symbol,
            "currency": currency,
        }),
        Incomplete::NoRate { currency, of } => json!({
            "cause": "no_rate",
            "currency": currency,
            "of": of,
        }),
        Incomplete::StaleRate {
            currency,
            session,
            of,
        } => json!({
            "cause": "stale_rate",
            "currency": currency,
            "session": session.to_string(),
            "of": of,
        }),
        Incomplete::Provisional { symbol, why } => json!({
            "cause": why,
            "symbol": symbol,
        }),
        Incomplete::NotCalculated { symbol } => json!({
            "cause": "not_calculated",
            "symbol": symbol,
        }),
        Incomplete::NegativeDay { symbol, date } => json!({
            "cause": "negative_day",
            "symbol": symbol,
            "date": date.to_string(),
        }),
        Incomplete::NoWeight => json!({ "cause": "no_weight" }),
        Incomplete::NoContributionRate { currency, date } => json!({
            "cause": "no_contribution_rate",
            "currency": currency,
            "date": date.to_string(),
        }),
    }
}

/// A stop's percentage as typed: « 15 », « 12.5 ».
fn percentage_text(value: Decimal) -> String {
    value.normalize().to_string()
}

/// A trailing stop as the page shows it (E05-REQ-74, 75, 76).
fn stop_json(stop: &StopView) -> Value {
    json!({
        "percentage": percentage_text(stop.percentage),
        "since": stop.since.to_string(),
        "changed_on": stop.changed_on.map(|d| d.to_string()),
        "highest": stop.highest.map(|c| json!({
            "close": stop_close_text(c.close),
            "session": c.session.to_string(),
        })),
        "level": stop.level.map(average_text),
        "close": stop.close.map(|c| json!({
            "close": stop_close_text(c.close),
            "session": c.session.to_string(),
        })),
        "distance": stop.distance.map(|d| d.to_string()),
        "fall_chf": stop.fall_chf.map(|f| f.to_string()),
        "reached": stop.reached,
        "provisional": stop.provisional,
    })
}

/// The stop form's values as the web application reads them (E05-REQ-71).
pub fn stop_preview_json(preview: &StopPreview) -> Value {
    let current_level = preview.current.as_ref().and_then(|c| c.level);
    json!({
        "percentage": percentage_text(preview.percentage),
        "highest": preview.highest.map(|c| json!({
            "close": stop_close_text(c.close),
            "session": c.session.to_string(),
        })),
        "level": preview.level.map(average_text),
        "current": preview.current.as_ref().map(|c| json!({
            "percentage": percentage_text(c.percentage),
            "level": c.level.map(average_text),
        })),
        // A looser percentage lowers the level of the stop that stands (defect D6).
        "lowers": matches!((preview.level, current_level), (Some(new), Some(now)) if new < now),
    })
}

/// A close: as stored, with 2 decimals at least.
fn price_text(value: Decimal) -> String {
    let mut value = value.normalize();
    if value.scale() < 2 {
        value.rescale(2);
    }
    value.to_string()
}

/// A close as a trailing stop reads it, rebased through the splits in use: 2 decimals at least,
/// 4 at most (half away from zero), as its level.
fn stop_close_text(value: Decimal) -> String {
    average_text(value)
}

/// An average cost per share: 2 decimals at least, 4 at most (half away from zero).
fn average_text(value: Decimal) -> String {
    let mut value = value
        .round_dp_with_strategy(4, DISPLAY_ROUNDING)
        .normalize();
    if value.scale() < 2 {
        value.rescale(2);
    }
    value.to_string()
}

/// The trade form's values as the web application reads them (E05-REQ-30, 31, 35, 36).
pub fn trade_preview_json(preview: &TradePreview) -> Value {
    json!({
        "quote_currency": preview.quote_currency,
        "company": preview.company,
        "account_currency": preview.account_currency,
        "proposed_amount": preview.proposed_amount.map(|a| a.to_string()),
        "implied_rate": preview.implied_rate.map(|r| {
            let mut r = r;
            r.rescale(4);
            r.to_string()
        }),
        "rate": preview.rate.as_ref().map(|r| json!({
            "rate": r.rate.normalize().to_string(),
            "session": r.session.to_string(),
        })),
        "rate_needed": preview.rate_needed,
        "currency_held": preview.currency_held,
        "country": preview.country,
        "open_splits": open_splits_json(&preview.open_splits),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn d(text: &str) -> Date {
        text.parse().unwrap()
    }

    fn dec(text: &str) -> Decimal {
        text.parse().unwrap()
    }

    /// E05-REQ-79 — the record of a decision says only what moved: a first 2:1 split, 10 → 20 at
    /// 600 → 300 in each bank account; a keep of a split already in use, nothing; a corrected ratio
    /// (2:1 in use, 3:1 confirmed on the same day), 20 → 30.
    #[test]
    fn a_split_records_only_what_it_moves() {
        let security = Uuid::from_u128(9);
        let (a, b) = (Uuid::from_u128(1), Uuid::from_u128(2));
        let accounts: Vec<BankAccountLine> = [a, b]
            .into_iter()
            .map(|id| BankAccountLine {
                id,
                currency: "CHF".to_string(),
                names: Vec::new(),
            })
            .collect();
        let buy = |account: Uuid, number: i32, date: &str, quantity: &str| PortfolioEntryLine {
            id: Uuid::now_v7(),
            number,
            kind: "buy".to_string(),
            date: Some(d(date)),
            account: Some(account),
            amount: Some(dec(quantity) * dec("600")),
            to_account: None,
            to_amount: None,
            member: None,
            author: "Anna".to_string(),
            recorded_at: jiff::Timestamp::UNIX_EPOCH,
            reason: None,
            reverses: None,
            replaces: None,
            trade: Some(steadyinvest_store::TradeLine {
                security,
                symbol: "NESN.SW".into(),
                company: None,
                quote_currency: "CHF".into(),
                quantity: dec(quantity),
                price: Some(dec("600")),
                fees: Some(Decimal::ZERO),
                rate: None,
                cost: None,
                cost_chf: None,
            }),
            income: None,
            stop: None,
        };
        let entries = [
            buy(a, 1, "2027-03-02", "10"),
            buy(b, 2, "2027-03-03", "4"),
            // On the split's day: on the new shares, not in the record.
            buy(a, 3, "2027-03-16", "7"),
        ];
        let split = |new: &str| FeedSplit {
            date: d("2027-03-16"),
            new_shares: dec(new),
            old_shares: Decimal::ONE,
        };
        let day = d("2027-03-16");
        let first = split_rescale(&entries, &accounts, security, day, &[], &[split("2")]);
        let read: Vec<_> = first
            .iter()
            .map(|l| {
                (
                    l.account,
                    l.quantity_before,
                    l.quantity_after,
                    l.average_before,
                    l.average_after,
                    l.cost_chf,
                )
            })
            .collect();
        assert_eq!(
            read,
            [
                (a, dec("10"), dec("20"), dec("600"), dec("300"), dec("6000")),
                (b, dec("4"), dec("8"), dec("600"), dec("300"), dec("2400")),
            ]
        );
        let kept = split_rescale(
            &entries,
            &accounts,
            security,
            day,
            &[split("2")],
            &[split("2")],
        );
        assert!(kept.is_empty());
        let corrected = split_rescale(
            &entries,
            &accounts,
            security,
            day,
            &[split("2")],
            &[split("3")],
        );
        assert_eq!(
            (corrected[0].quantity_before, corrected[0].quantity_after),
            (dec("20"), dec("30"))
        );
    }

    /// Review of story 7 — a bank account whose quantity its splits cannot count, out of the range
    /// of exact decimals: the holding keeps the other account's 5 shares and their cost, shows no
    /// value, and names the holding as not calculated, never a cost of 0 read as a value.
    #[test]
    fn a_quantity_out_of_range_leaves_its_account_out_and_names_the_holding() {
        let security = Uuid::from_u128(9);
        let (a, b) = (Uuid::from_u128(1), Uuid::from_u128(2));
        let accounts: Vec<BankAccountLine> = [a, b]
            .into_iter()
            .map(|id| BankAccountLine {
                id,
                currency: "CHF".to_string(),
                names: Vec::new(),
            })
            .collect();
        let buy = |account: Uuid, number: i32, date: &str, quantity: &str| PortfolioEntryLine {
            id: Uuid::now_v7(),
            number,
            kind: "buy".to_string(),
            date: Some(d(date)),
            account: Some(account),
            amount: Some(dec(quantity) * dec("60")),
            to_account: None,
            to_amount: None,
            member: None,
            author: "Anna".to_string(),
            recorded_at: jiff::Timestamp::UNIX_EPOCH,
            reason: None,
            reverses: None,
            replaces: None,
            trade: Some(steadyinvest_store::TradeLine {
                security,
                symbol: "NESN.SW".into(),
                company: None,
                quote_currency: "CHF".into(),
                quantity: dec(quantity),
                price: Some(dec("60")),
                fees: Some(Decimal::ZERO),
                rate: None,
                cost: None,
                cost_chf: None,
            }),
            income: None,
            stop: None,
        };
        let huge = |date: &str| FeedSplit {
            date: d(date),
            new_shares: dec("10000000000"),
            old_shares: Decimal::ONE,
        };
        let market = Market {
            in_use: HashMap::from([(
                security,
                vec![huge("2027-03-10"), huge("2027-03-11"), huge("2027-03-12")],
            )]),
            ..Market::default()
        };
        let entries = [buy(a, 1, "2027-03-02", "10"), buy(b, 2, "2027-03-13", "5")];
        let mut found = holdings_of(&entries, &accounts, &market, None);
        assert_eq!(found.len(), 1);
        let h = &found[0];
        assert!(h.not_calculated);
        assert_eq!((h.quantity, h.cost_chf), (dec("5"), dec("300.00")));
        assert_eq!(h.accounts, [(b, dec("5"))]);
        let causes = value_holdings(&mut found, &market, d("2027-03-14"), None);
        assert!(causes.contains(&Incomplete::NotCalculated {
            symbol: "NESN.SW".into()
        }));
        assert_eq!((found[0].value, found[0].value_chf), (None, None));
    }

    #[test]
    fn an_amount_is_above_zero_with_cents_at_most() {
        assert_eq!(checked_amount("10000").unwrap().to_string(), "10000.00");
        assert_eq!(checked_amount("10.5").unwrap().to_string(), "10.50");
        assert_eq!(checked_amount("10.500").unwrap().to_string(), "10.50");
        for bad in ["0", "-5", "10.005", "", "1e3", "abc", "0.00"] {
            assert!(
                matches!(checked_amount(bad), Err(Refusal::InvalidAmount { .. })),
                "{bad}"
            );
        }
    }

    /// An amount or fees beyond 15 digits before the point are refused before `numeric(20, 2)`
    /// would refuse them: a refusal, never an error of the database.
    #[test]
    fn amounts_and_fees_have_15_digits_at_most() {
        let most = "999999999999999.99";
        assert_eq!(checked_amount(most).unwrap().to_string(), most);
        assert_eq!(checked_fees(Some(most)).unwrap().to_string(), most);
        for bad in ["1000000000000000", "10000000000000000000", "1e19"] {
            assert!(
                matches!(checked_amount(bad), Err(Refusal::InvalidAmount { .. })),
                "{bad}"
            );
            assert!(
                matches!(checked_fees(Some(bad)), Err(Refusal::InvalidFees { .. })),
                "{bad}"
            );
        }
    }

    #[test]
    fn a_currency_is_an_active_iso_code_as_typed() {
        assert_eq!(checked_currency("CHF").unwrap(), "CHF");
        for bad in ["chf", "CHFX", "CH", "C1F", "ÉUR", "", "CFH", "XAU", "HRK"] {
            assert!(checked_currency(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn a_name_is_folded_and_compared_in_lower_case() {
        assert_eq!(
            checked_account_name("  UBS   CHF ").unwrap(),
            ("UBS CHF".to_string(), "ubs chf".to_string())
        );
        assert!(checked_account_name("   ").is_err());
        assert!(checked_account_name(&"a".repeat(61)).is_err());
        assert!(checked_account_name(&"a".repeat(60)).is_ok());
    }

    #[test]
    fn a_date_is_not_after_today() {
        let today = d("2027-03-14");
        assert_eq!(checked_date("2027-03-14", today).unwrap(), today);
        assert!(matches!(
            checked_date("2027-03-15", today),
            Err(Refusal::FutureDate { .. })
        ));
        for bad in ["14.03.2027", "2027-3-14", "", "2027-02-30"] {
            assert!(
                matches!(checked_date(bad, today), Err(Refusal::InvalidDate)),
                "{bad}"
            );
        }
    }

    /// numeric(20, 2) holds every amount that is taken; a unit of hundredths has no rate of its own.
    #[test]
    fn amounts_fit_the_column_and_currencies_are_main_units() {
        assert!(checked_amount("999999999999999.99").is_ok());
        assert!(checked_amount("1000000000000000").is_err());
        for code in ["GBX", "ILA", "chf", "CH"] {
            assert!(checked_currency(code).is_err(), "{code}");
        }
        assert_eq!(checked_currency("GBP").unwrap(), "GBP");
    }

    /// E05-REQ-29 — a quantity above zero with 6 decimals at most; a price above zero; fees of
    /// zero or more in cents, none when left empty; a typed rate above zero.
    #[test]
    fn the_numbers_of_a_trade() {
        assert_eq!(checked_quantity(Some("1.123456")).unwrap(), dec("1.123456"));
        for bad in ["0", "-1", "1.1234567", "", "1000000000000"] {
            assert!(checked_quantity(Some(bad)).is_err(), "{bad}");
        }
        assert!(checked_quantity(None).is_err());
        assert_eq!(checked_price(Some("90.125")).unwrap(), dec("90.125"));
        assert!(checked_price(Some("0")).is_err());
        assert_eq!(checked_fees(None).unwrap().to_string(), "0.00");
        assert_eq!(checked_fees(Some("15")).unwrap().to_string(), "15.00");
        assert!(checked_fees(Some("-1")).is_err());
        assert!(checked_fees(Some("1.005")).is_err());
        assert_eq!(checked_rate("0.9123").unwrap(), dec("0.9123"));
        // E05-REQ-45 — a cost above zero, in cents.
        assert_eq!(checked_cost(Some("4000")).unwrap().to_string(), "4000.00");
        for bad in ["0", "-1", "1.005", ""] {
            assert!(
                matches!(
                    checked_cost(Some(bad)),
                    Err(Refusal::InvalidCost { decimals: 2 })
                ),
                "{bad}"
            );
        }
        assert!(checked_cost(None).is_err());
        assert!(checked_rate("0").is_err());
        assert_eq!(average_text(dec("111")), "111.00");
        assert_eq!(average_text(dec("100.555555")), "100.5556");
    }

    #[test]
    fn a_reason_is_needed() {
        assert!(checked_reason("  ").is_err());
        assert_eq!(checked_reason(" typing error ").unwrap(), "typing error");
        assert!(checked_reason(&"x".repeat(501)).is_err());
    }

    /// E05-REQ-16 — a withdrawal dated before the deposit: below zero from its day until the
    /// deposit's; the entries of one day count together.
    #[test]
    fn negative_cash_is_dated() {
        let a = Uuid::from_u128(1);
        let m = |date: &str, amount: &str| Movement {
            account: a,
            date: d(date),
            amount: dec(amount),
        };
        let moves = [m("2027-03-10", "10000"), m("2027-03-01", "-2000")];
        assert_eq!(
            negative_span(a, &moves),
            Some((d("2027-03-01"), Some(d("2027-03-10"))))
        );
        assert_eq!(negative_span(a, &moves[1..]), Some((d("2027-03-01"), None)));
        // Recovered, then below zero again: negative since the latest fall, with no end.
        let again = [
            m("2027-03-01", "-2000"),
            m("2027-03-10", "10000"),
            m("2027-04-01", "-9000"),
        ];
        assert_eq!(negative_span(a, &again), Some((d("2027-04-01"), None)));
        // Two periods below zero with a positive one between: only the latest, never 01.03 to
        // 05.04, which would cover the days above zero from 10.03 to 31.03.
        let back = [
            m("2027-03-01", "-2000"),
            m("2027-03-10", "3000"),
            m("2027-04-01", "-2000"),
            m("2027-04-05", "5000"),
        ];
        assert_eq!(
            negative_span(a, &back),
            Some((d("2027-04-01"), Some(d("2027-04-05"))))
        );
        // Below zero for several days in a row: the period starts on its first day.
        let long = [
            m("2027-03-01", "-2000"),
            m("2027-03-05", "-1000"),
            m("2027-03-10", "5000"),
        ];
        assert_eq!(
            negative_span(a, &long),
            Some((d("2027-03-01"), Some(d("2027-03-10"))))
        );
        // Back to exactly zero on a later day counts as recovered.
        let zero = [m("2027-03-01", "-2000"), m("2027-03-04", "2000")];
        assert_eq!(
            negative_span(a, &zero),
            Some((d("2027-03-01"), Some(d("2027-03-04"))))
        );
        let same_day = [m("2027-03-01", "-2000"), m("2027-03-01", "2000")];
        assert_eq!(negative_span(a, &same_day), None);
        assert_eq!(negative_span(Uuid::from_u128(2), &moves), None);
    }

    /// The binary search of a close and of a rate gives what the scan from the latest gave: the
    /// last of the day or before it, none before the first, the latest after the last.
    #[test]
    fn the_close_and_the_rate_of_a_day_by_binary_search() {
        let security = Uuid::from_u128(7);
        let close = |period: &str| steadyinvest_store::Fact {
            id: Uuid::now_v7(),
            kind: "price".into(),
            period: period.into(),
            revision: 1,
            value: dec("1"),
            currency: "CHF".into(),
            provider: "eodhd".into(),
            first_seen_at: Timestamp::UNIX_EPOCH,
            author: None,
        };
        let rate = |session: &str| StoredRate {
            currency: "USD".into(),
            session: d(session),
            rate: dec("0.8"),
        };
        let days = ["2026-01-05", "2026-01-07", "2026-01-12"];
        let mut market = Market::default();
        market
            .closes
            .insert(security, days.iter().map(|p| close(p)).collect());
        market
            .rates
            .insert("USD".into(), days.iter().map(|p| rate(p)).collect());
        for (on, found) in [
            ("2026-01-04", None),
            ("2026-01-05", Some("2026-01-05")),
            ("2026-01-06", Some("2026-01-05")),
            ("2026-01-07", Some("2026-01-07")),
            ("2026-01-11", Some("2026-01-07")),
            ("2026-01-12", Some("2026-01-12")),
            ("2027-06-30", Some("2026-01-12")),
        ] {
            let close = market.close(security, Some(d(on))).map(|c| c.period);
            assert_eq!(close.as_deref(), found, "{on}");
            let rate = market.rate("USD", Some(d(on))).map(|r| r.session);
            assert_eq!(rate, found.map(d), "{on}");
        }
        assert_eq!(market.close(security, None).unwrap().period, "2026-01-12");
        assert_eq!(
            market.close(security, Some(jiff::civil::date(-1, 6, 30))),
            None
        );
    }
}
