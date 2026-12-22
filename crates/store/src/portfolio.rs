//! The group's portfolio (epic 5, story 1): bank accounts, their names and the entries of their
//! cash. Everything is only added: a rename adds a name, a correction or a cancellation adds a
//! reversal that names the entry it reverses (INV-4, AD-9). Every change is written under one lock
//! of the portfolio, so that the numbers of the entries follow one another and an entry is reversed
//! once.

use crate::updates::JobStore;
use crate::{Store, StoreError};
use jiff::Timestamp;
use jiff::civil::Date;
use jiff_sqlx::ToSqlx;
use rust_decimal::Decimal;
use sqlx::{PgConnection, Row};
use uuid::Uuid;

/// The changes of the portfolio are written one at a time.
const LOCK_PORTFOLIO: i64 = 7_305_823;

/// The kinds of entry of this story; later stories add theirs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CashKind {
    Deposit,
    Withdrawal,
    Transfer,
}

impl CashKind {
    pub fn code(self) -> &'static str {
        match self {
            Self::Deposit => "deposit",
            Self::Withdrawal => "withdrawal",
            Self::Transfer => "transfer",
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
    Record(CashEntry),
    Correct {
        entry: Uuid,
        reason: String,
        replacement: CashEntry,
    },
    Cancel {
        entry: Uuid,
        reason: String,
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
    /// `deposit`, `withdrawal`, `transfer` or `reversal`.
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
}

async fn lock(db: &mut PgConnection) -> Result<(), sqlx::Error> {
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

async fn next_number(db: &mut PgConnection) -> Result<i32, sqlx::Error> {
    sqlx::query_scalar("SELECT coalesce(max(number), 0) + 1 FROM portfolio_entries")
        .fetch_one(db)
        .await
}

/// Add an entry of cash, or a replacement of `replaces`; its number.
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
async fn accounts_exist(db: &mut PgConnection, entry: &CashEntry) -> Result<bool, sqlx::Error> {
    if !account_exists(db, entry.account).await? {
        return Ok(false);
    }
    match entry.to_account {
        Some(to) => account_exists(db, to).await,
        None => Ok(true),
    }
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
    /// neither.
    pub async fn portfolio_command(
        &self,
        key: Uuid,
        author: Uuid,
        command: &PortfolioCommand,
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
                let number = add_cash(&mut tx, entry, None, author, now).await?;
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
                if kind != replacement.kind.code() {
                    return Ok(PortfolioOutcome::KindDiffers);
                }
                if !accounts_exist(&mut tx, replacement).await? {
                    return Ok(PortfolioOutcome::UnknownAccount);
                }
                let reversal = add_reversal(&mut tx, *entry, reason, author, now).await?;
                let number = add_cash(&mut tx, replacement, Some(*entry), author, now).await?;
                Recorded {
                    entries: vec![reversal, number],
                    bank_account: None,
                }
            }
            PortfolioCommand::Cancel { entry, reason } => {
                if let Err(why) = reversible(&mut tx, *entry).await? {
                    return Ok(why);
                }
                let reversal = add_reversal(&mut tx, *entry, reason, author, now).await?;
                Recorded {
                    entries: vec![reversal],
                    bank_account: None,
                }
            }
        };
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
            "SELECT e.*, m.name AS author FROM portfolio_entries e \
             JOIN members m ON m.id = e.author_id ORDER BY e.number DESC",
        )
        .fetch_all(&self.pool)
        .await?;
        let mut entries = Vec::with_capacity(rows.len());
        for r in &rows {
            let date: Option<jiff_sqlx::Date> = r.try_get("entry_date")?;
            let at: jiff_sqlx::Timestamp = r.try_get("recorded_at")?;
            entries.push(PortfolioEntryLine {
                id: r.try_get("id")?,
                number: r.try_get("number")?,
                kind: r.try_get("kind")?,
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
            });
        }
        Ok(entries)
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
