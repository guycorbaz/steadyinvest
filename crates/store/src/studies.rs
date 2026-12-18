//! Studies, their revisions and the facts each revision uses. Records are added, never changed
//! (INV-4); only the fold state of a member changes.

use crate::securities::{Fact, facts_of, insert_security, latest_profile, lock, security};
use crate::{Store, StoreError};
use jiff::Timestamp;
use jiff_sqlx::ToSqlx;
use sqlx::{PgConnection, Row};
use uuid::Uuid;

/// The yearly facts that a study uses. Price and trailing earnings follow the market (E03-REQ-26).
pub const YEARLY_KINDS: [&str; 7] = [
    "sales",
    "eps",
    "high_price",
    "low_price",
    "dividend_per_share",
    "pre_tax_profit",
    "book_value_per_share",
];

/// What a member asks for when creating a study.
#[derive(Debug, Clone)]
pub struct NewStudy<'a> {
    pub symbol: &'a str,
    /// From the stored facts of a fetch (E03-REQ-17); otherwise empty (E03-REQ-19).
    pub from_facts: bool,
    /// The quote currency of an empty study of a security that no fetch described.
    pub quote_currency: Option<&'a str>,
    pub company_name: Option<&'a str>,
    /// The judgments of the first revision, as JSON.
    pub judgment: &'a str,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Creation {
    Created(Uuid),
    /// The security has a study: this one (E03-REQ-16).
    Existing(Uuid),
    /// No fetch brought this security.
    UnknownSecurity,
    /// An empty study of a security that no fetch described needs its currency.
    NoCurrency,
}

/// One line of the list of studies.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StudyLine {
    pub id: Uuid,
    pub symbol: String,
    pub company_name: Option<String>,
    pub created_by: String,
    pub created_at: Timestamp,
}

/// A revision of a study.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Revision {
    pub number: i32,
    pub kind: String,
    /// The judgments, as JSON.
    pub judgment: String,
    pub rationale: Option<String>,
    pub author: String,
    pub at: Timestamp,
}

/// A study as its latest revision gives it, with every fact of its security.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StoredStudy {
    pub id: Uuid,
    pub symbol: String,
    pub company_name: Option<String>,
    pub exchange: Option<String>,
    pub quote_currency: String,
    pub statement_currency: Option<String>,
    /// The provider's hundredths code (`GBX`…) of the last fetch.
    pub listing_subunit: Option<String>,
    pub created_by: String,
    pub created_at: Timestamp,
    pub revision: Revision,
    /// The fact revisions that the latest revision uses (E03-REQ-25).
    pub used: Vec<Uuid>,
    /// Every revision of every fact of the security.
    pub facts: Vec<Fact>,
}

async fn study_of(db: &mut PgConnection, security: Uuid) -> Result<Option<Uuid>, sqlx::Error> {
    sqlx::query_scalar("SELECT id FROM studies WHERE security_id = $1")
        .bind(security)
        .fetch_optional(db)
        .await
}

#[allow(clippy::too_many_arguments)]
async fn insert_revision(
    db: &mut PgConnection,
    study: Uuid,
    number: i32,
    kind: &str,
    judgment: &str,
    rationale: Option<&str>,
    author: Uuid,
    now: Timestamp,
) -> Result<Uuid, sqlx::Error> {
    let id = Uuid::now_v7();
    sqlx::query(
        "INSERT INTO study_revisions (id, study_id, number, kind, judgment, rationale, author_id, \
         created_at) VALUES ($1, $2, $3, $4, $5::jsonb, $6, $7, $8)",
    )
    .bind(id)
    .bind(study)
    .bind(number)
    .bind(kind)
    .bind(judgment)
    .bind(rationale)
    .bind(author)
    .bind(now.to_sqlx())
    .execute(db)
    .await?;
    Ok(id)
}

impl Store {
    /// Create the study of a security, or give the one it has (E03-REQ-16). A study from a fetch
    /// uses the latest revision of each yearly fact (E03-REQ-17, E03-REQ-25).
    pub async fn create_study(
        &self,
        new: &NewStudy<'_>,
        member: Uuid,
        now: Timestamp,
    ) -> Result<Creation, StoreError> {
        let mut tx = self.pool.begin().await?;
        lock(&mut tx, new.symbol).await?;
        let security = match security(&mut tx, new.symbol).await? {
            Some(id) => id,
            None if new.from_facts => return Ok(Creation::UnknownSecurity),
            None => {
                let Some(_) = new.quote_currency else {
                    return Ok(Creation::NoCurrency);
                };
                insert_security(&mut tx, new.symbol, now).await?
            }
        };
        if let Some(id) = study_of(&mut tx, security).await? {
            return Ok(Creation::Existing(id));
        }
        let profile = latest_profile(&mut tx, security).await?;
        if new.from_facts && profile.is_none() {
            return Ok(Creation::UnknownSecurity);
        }
        // What the provider says of the company wins over what a member typed for an empty study.
        let (name, quote, statements) = match &profile {
            Some(p) => (
                p.name.clone(),
                p.quote_currency.clone(),
                p.statement_currency.clone(),
            ),
            None => match new.quote_currency {
                Some(quote) => (
                    new.company_name.map(str::to_string),
                    quote.to_string(),
                    None,
                ),
                None => return Ok(Creation::NoCurrency),
            },
        };
        let id = Uuid::now_v7();
        sqlx::query(
            "INSERT INTO studies (id, security_id, company_name, quote_currency, \
             statement_currency, created_by, created_at) VALUES ($1, $2, $3, $4, $5, $6, $7)",
        )
        .bind(id)
        .bind(security)
        .bind(&name)
        .bind(&quote)
        .bind(&statements)
        .bind(member)
        .bind(now.to_sqlx())
        .execute(&mut *tx)
        .await?;
        let revision =
            insert_revision(&mut tx, id, 1, "created", new.judgment, None, member, now).await?;
        if new.from_facts {
            sqlx::query(
                "INSERT INTO study_revision_facts (revision_id, fact_id) \
                 SELECT $1, f.id FROM (SELECT DISTINCT ON (kind, period) id, kind FROM facts \
                   WHERE security_id = $2 ORDER BY kind, period, revision DESC) f \
                 WHERE f.kind = ANY($3)",
            )
            .bind(revision)
            .bind(security)
            .bind(&YEARLY_KINDS[..])
            .execute(&mut *tx)
            .await?;
        }
        tx.commit().await?;
        Ok(Creation::Created(id))
    }

    /// Add a revision with these judgments; it uses the same facts as the one before. `None` when
    /// there is no such study.
    #[cfg(feature = "testing")]
    pub async fn add_study_revision(
        &self,
        study: Uuid,
        kind: &str,
        judgment: &str,
        rationale: Option<&str>,
        author: Uuid,
        now: Timestamp,
    ) -> Result<Option<i32>, StoreError> {
        let mut tx = self.pool.begin().await?;
        let symbol: Option<String> = sqlx::query_scalar(
            "SELECT s.symbol FROM studies t JOIN securities s ON s.id = t.security_id \
             WHERE t.id = $1",
        )
        .bind(study)
        .fetch_optional(&mut *tx)
        .await?;
        let Some(symbol) = symbol else {
            return Ok(None);
        };
        lock(&mut tx, &symbol).await?;
        let (last, number): (Uuid, i32) = sqlx::query_as(
            "SELECT id, number FROM study_revisions WHERE study_id = $1 \
             ORDER BY number DESC LIMIT 1",
        )
        .bind(study)
        .fetch_one(&mut *tx)
        .await?;
        let revision = insert_revision(
            &mut tx,
            study,
            number + 1,
            kind,
            judgment,
            rationale,
            author,
            now,
        )
        .await?;
        sqlx::query(
            "INSERT INTO study_revision_facts (revision_id, fact_id) \
             SELECT $1, fact_id FROM study_revision_facts WHERE revision_id = $2",
        )
        .bind(revision)
        .bind(last)
        .execute(&mut *tx)
        .await?;
        tx.commit().await?;
        Ok(Some(number + 1))
    }

    /// The study of a security, if it has one.
    pub async fn study_of(&self, symbol: &str) -> Result<Option<Uuid>, StoreError> {
        let mut db = self.pool.acquire().await?;
        let Some(security) = security(&mut db, symbol).await? else {
            return Ok(None);
        };
        Ok(study_of(&mut db, security).await?)
    }

    /// Every study, by symbol (E03-REQ-20).
    pub async fn studies(&self) -> Result<Vec<StudyLine>, StoreError> {
        let rows = sqlx::query(
            "SELECT t.id, s.symbol, t.company_name, m.name AS created_by, t.created_at \
             FROM studies t JOIN securities s ON s.id = t.security_id \
             JOIN members m ON m.id = t.created_by ORDER BY s.symbol",
        )
        .fetch_all(&self.pool)
        .await?;
        rows.iter()
            .map(|r| {
                let at: jiff_sqlx::Timestamp = r.try_get("created_at")?;
                Ok(StudyLine {
                    id: r.try_get("id")?,
                    symbol: r.try_get("symbol")?,
                    company_name: r.try_get("company_name")?,
                    created_by: r.try_get("created_by")?,
                    created_at: at.to_jiff(),
                })
            })
            .collect::<Result<_, sqlx::Error>>()
            .map_err(Into::into)
    }

    /// A study with its latest revision and the facts of its security.
    pub async fn study(&self, id: Uuid) -> Result<Option<StoredStudy>, StoreError> {
        let mut db = self.pool.acquire().await?;
        let row = sqlx::query(
            "SELECT t.*, s.symbol, m.name AS creator FROM studies t \
             JOIN securities s ON s.id = t.security_id JOIN members m ON m.id = t.created_by \
             WHERE t.id = $1",
        )
        .bind(id)
        .fetch_optional(&mut *db)
        .await?;
        let Some(row) = row else {
            return Ok(None);
        };
        let security: Uuid = row.try_get("security_id")?;
        let revision = sqlx::query(
            "SELECT r.*, r.judgment::text AS judgment_text, m.name AS author \
             FROM study_revisions r JOIN members m ON m.id = r.author_id \
             WHERE r.study_id = $1 ORDER BY r.number DESC LIMIT 1",
        )
        .bind(id)
        .fetch_one(&mut *db)
        .await?;
        let revision_id: Uuid = revision.try_get("id")?;
        let used = sqlx::query_scalar(
            "SELECT fact_id FROM study_revision_facts WHERE revision_id = $1 ORDER BY fact_id",
        )
        .bind(revision_id)
        .fetch_all(&mut *db)
        .await?;
        let profile = latest_profile(&mut db, security).await?;
        let facts = facts_of(&mut db, security).await?;
        let created: jiff_sqlx::Timestamp = row.try_get("created_at")?;
        let at: jiff_sqlx::Timestamp = revision.try_get("created_at")?;
        Ok(Some(StoredStudy {
            id,
            symbol: row.try_get("symbol")?,
            company_name: row.try_get("company_name")?,
            exchange: profile.as_ref().and_then(|p| p.exchange.clone()),
            quote_currency: row.try_get("quote_currency")?,
            statement_currency: row.try_get("statement_currency")?,
            listing_subunit: profile.and_then(|p| p.listing_subunit),
            created_by: row.try_get("creator")?,
            created_at: created.to_jiff(),
            revision: Revision {
                number: revision.try_get("number")?,
                kind: revision.try_get("kind")?,
                judgment: revision.try_get("judgment_text")?,
                rationale: revision.try_get("rationale")?,
                author: revision.try_get("author")?,
                at: at.to_jiff(),
            },
            used,
            facts,
        }))
    }

    /// Keep a section of a study folded or open for a member (E03-REQ-22).
    pub async fn set_fold(
        &self,
        member: Uuid,
        study: Uuid,
        section: i16,
        folded: bool,
    ) -> Result<(), StoreError> {
        sqlx::query(
            "INSERT INTO study_folds (member_id, study_id, section, folded) \
             VALUES ($1, $2, $3, $4) \
             ON CONFLICT (member_id, study_id, section) DO UPDATE SET folded = EXCLUDED.folded",
        )
        .bind(member)
        .bind(study)
        .bind(section)
        .bind(folded)
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    /// The sections of a study that a member keeps folded.
    pub async fn folded(&self, member: Uuid, study: Uuid) -> Result<Vec<i16>, StoreError> {
        Ok(sqlx::query_scalar(
            "SELECT section FROM study_folds WHERE member_id = $1 AND study_id = $2 AND folded \
             ORDER BY section",
        )
        .bind(member)
        .bind(study)
        .fetch_all(&self.pool)
        .await?)
    }
}
