//! The group's one portfolio (epic 5, story 1): bank accounts, each in one currency, with deposits,
//! withdrawals and transfers, and the correction or cancellation of an entry by a reversal that
//! keeps it (INV-4, AD-9).
//!
//! Every value of the page is calculated here, with exact decimals (INV-5, AD-10); the browser
//! only writes them. Every member reads the portfolio, amounts included; the studies level changes
//! it (`RecordTrades`). No key reads or changes it: both permissions are closed to agents, and no
//! function of the agents names them (INV-14, E05-REQ-24).

use crate::entry::number;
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
    BankAccountLine, CashEntry, CashKind, PortfolioCommand, PortfolioEntryLine, PortfolioOutcome,
    Recorded, StoredRate,
};
use uuid::Uuid;

/// E05-REQ-03
pub const BANK_ACCOUNT_NAME_MAX: usize = 60;
/// The reason of a correction or a cancellation (E05-REQ-19).
pub const REASON_MAX: usize = 500;
/// E05-REQ-11 — cash carries cents at most.
pub const CASH_DECIMALS: u32 = 2;
/// The currency of the portfolio's totals.
const CHF: &str = "CHF";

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
            "deposit" => found.push(Movement {
                account,
                date,
                amount,
            }),
            "withdrawal" => found.push(Movement {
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
fn checked_reason(reason: &str) -> Result<String, Refusal> {
    let reason = reason.trim();
    let count = reason.chars().count();
    let allowed = |c: char| !c.is_control() || matches!(c, '\n' | '\r' | '\t');
    if count == 0 || count > REASON_MAX || !reason.chars().all(allowed) {
        return Err(Refusal::InvalidReason { max: REASON_MAX });
    }
    Ok(reason.to_string())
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
    ) -> Result<Recorded, Refusal> {
        let now = self.clock.now();
        outcome(
            self.store
                .portfolio_command(key, author, command, now)
                .await?,
        )
    }

    /// E05-REQ-01, 15, 16, 21, 90 — the Portfolio page, for every member; never for a key.
    pub async fn portfolio(&self, caller: &Caller) -> Result<PortfolioView, Refusal> {
        let member = caller.allowed(Permission::ReadPortfolio)?;
        let may_record = member.may(Permission::RecordTrades);
        let accounts = self.store.bank_accounts().await?;
        let entries = self.store.portfolio_entries().await?;
        let rates: HashMap<String, StoredRate> = self
            .store
            .latest_rates()
            .await?
            .into_iter()
            .map(|r| (r.currency.clone(), r))
            .collect();
        let moves = movements(&entries);
        let mut total_chf = Decimal::ZERO;
        let mut left_out = Vec::new();
        let mut views = Vec::with_capacity(accounts.len());
        for line in accounts {
            let mut cash = cash_of(line.id, &moves);
            cash.rescale(CASH_DECIMALS);
            let rate = rates.get(&line.currency).cloned();
            let factor = if line.currency == CHF {
                Some(Decimal::ONE)
            } else {
                rate.as_ref().map(|r| r.rate)
            };
            let cash_chf = factor
                .and_then(|f| convert(cash, f))
                .map(|v| v.round_dp_with_strategy(CASH_DECIMALS, DISPLAY_ROUNDING));
            match cash_chf {
                Some(chf) => total_chf += chf,
                None => left_out.push(line.name().to_string()),
            }
            views.push(AccountView {
                negative: negative_span(line.id, &moves),
                rate: (line.currency != CHF).then_some(rate).flatten(),
                line,
                cash,
                cash_chf,
            });
        }
        let members = self.named_members().await?;
        Ok(PortfolioView {
            may_record,
            today: self.today().await?,
            accounts: views,
            total_chf,
            left_out,
            only_member: only_open(&members),
            members,
            entries,
        })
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
        self.portfolio_write(key, author, &command).await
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
        self.portfolio_write(key, author, &command).await
    }

    /// E05-REQ-07 to 14 — a deposit, a withdrawal or a transfer.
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
        let command = PortfolioCommand::Record(self.context().await?.checked(request)?);
        self.portfolio_write(key, author, &command).await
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
        let replacement = self.context().await?.checked(request)?;
        let command = PortfolioCommand::Correct {
            entry,
            reason,
            replacement,
        };
        self.portfolio_write(key, author, &command).await
    }

    /// E05-REQ-18, 19, 20 — a reversal of the entry, without a replacement; the entry stays.
    pub async fn cancel_entry(
        &self,
        caller: &Caller,
        key: Uuid,
        entry: Uuid,
        reason: &str,
    ) -> Result<Recorded, Refusal> {
        let author = match self.before_change(caller, key, "cancel").await? {
            Ok(author) => author,
            Err(done) => return Ok(done),
        };
        let command = PortfolioCommand::Cancel {
            entry,
            reason: checked_reason(reason)?,
        };
        self.portfolio_write(key, author, &command).await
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
}
