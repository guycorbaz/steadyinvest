//! Studies: creation from a fetch or empty, reading as the SSG form, the price and the fold state
//! (E03-REQ-16 to 30).

use crate::provider::checked_ticker;
use crate::{Caller, Permission, Refusal, Services};
use jiff::SignedDuration;
use std::collections::BTreeMap;
use steadyinvest_contract::{
    Cell, Coverage, ForecastLowOption, Freshness, Judgment, MarketFacts, Money, PriceFact,
    PriceOrigin, Provenance, Review, Source, Study, TrailingEpsFact, YearData,
};
use steadyinvest_core::SsgOutputs;
use steadyinvest_ingestion::fetch_close;
use steadyinvest_store::{Creation, Fact, NewFact, NewStudy, StoredStudy, StudyLine, YEARLY_KINDS};
use uuid::Uuid;

const NAME_MAX: usize = 100;
/// "Refresh price" asks for the bars of this many days: enough for long holidays, one request.
const REFRESH_DAYS: i64 = 14;
/// The sections of the form, which a member folds (E03-REQ-22).
pub const SECTIONS: std::ops::RangeInclusive<i16> = 1..=5;

/// What a member gives to create a study.
#[derive(Debug, Clone, Default)]
pub struct StudyRequest {
    pub ticker: String,
    /// Empty: no fetched fact (E03-REQ-19).
    pub empty: bool,
    /// For an empty study of a security that no fetch described.
    pub currency: Option<String>,
    pub company_name: Option<String>,
}

/// The study created, or the one the security already had (E03-REQ-16).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Opened {
    pub id: Uuid,
    pub existed: bool,
}

/// One fact cell of the form: the revision the study uses and the ones before it (E03-REQ-24).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CellView {
    pub fact: Fact,
    /// Earlier revisions of the same figure, oldest first.
    pub earlier: Vec<Fact>,
}

/// One year of the form: each yearly kind, `None` when missing (E03-REQ-18).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct YearView {
    pub year: i32,
    pub cells: Vec<(&'static str, Option<CellView>)>,
}

/// A study as a member reads it (E03-REQ-21): the facts it uses, the latest price and trailing
/// earnings, and the figures of the engine calculated from them (E03-REQ-28).
#[derive(Debug, Clone)]
pub struct StudyView {
    pub stored: StoredStudy,
    pub judgment: Judgment,
    pub years: Vec<YearView>,
    /// The latest price: it follows the market and is not pinned (E03-REQ-26).
    pub price: Option<Fact>,
    pub trailing_eps: Option<Fact>,
    /// `None` when the facts cannot be brought into one frame.
    pub outputs: Option<SsgOutputs>,
    /// The sections that this member keeps folded.
    pub folded: Vec<i16>,
}

fn empty_judgment() -> Judgment {
    Judgment {
        estimated_high_eps: None,
        estimated_low_eps: None,
        projected_sales_growth_pct: None,
        projected_eps_growth_pct: None,
        judged_avg_high_pe: None,
        judged_avg_low_pe: None,
        forecast_low_option: ForecastLowOption::AvgLowPeTimesEps,
        recent_severe_low: None,
        present_full_year_dividend: None,
        ai_placed: Default::default(),
    }
}

fn checked_currency(currency: Option<&str>) -> Result<Option<String>, Refusal> {
    match currency.map(str::trim).filter(|c| !c.is_empty()) {
        None => Ok(None),
        Some(c) if c.len() == 3 && c.chars().all(|c| c.is_ascii_alphabetic()) => {
            Ok(Some(c.to_ascii_uppercase()))
        }
        Some(_) => Err(Refusal::InvalidCurrency),
    }
}

fn checked_name(name: Option<&str>) -> Result<Option<String>, Refusal> {
    match name.map(str::trim).filter(|n| !n.is_empty()) {
        None => Ok(None),
        Some(n) if n.chars().count() <= NAME_MAX && !n.chars().any(char::is_control) => {
            Ok(Some(n.to_string()))
        }
        Some(_) => Err(Refusal::InvalidName { max: NAME_MAX }),
    }
}

/// The latest revision of the latest period of a kind: price by session date, trailing earnings
/// by period.
fn latest(facts: &[Fact], kind: &str) -> Option<Fact> {
    facts
        .iter()
        .filter(|f| f.kind == kind)
        .max_by(|a, b| (&a.period, a.revision).cmp(&(&b.period, b.revision)))
        .cloned()
}

fn provenance(fact: &Fact) -> Provenance {
    Provenance {
        source: Source::Provider,
        logical_version: u64::try_from(fact.revision).unwrap_or_default(),
        timestamp: steadyinvest_contract::Timestamp(fact.first_seen_at.to_string()),
        hash_of_dependencies: String::new(),
        ai_origin: None,
    }
}

/// A cell for the engine. No cell is checked yet: tags come with the entry of figures.
fn cell(fact: Option<&Fact>) -> Cell {
    Cell {
        value: fact.map(|f| Money::from(f.value)),
        source: Source::Provider,
        freshness: Freshness::Current,
        review: Review::None,
        coverage: if fact.is_some() {
            Coverage::Present
        } else {
            Coverage::ToFill
        },
        provenance: fact.map(provenance).unwrap_or(Provenance {
            source: Source::Provider,
            logical_version: 0,
            timestamp: steadyinvest_contract::Timestamp(String::new()),
            hash_of_dependencies: String::new(),
            ai_origin: None,
        }),
        pending: None,
    }
}

/// The years of the form from the facts the study uses, each kind in its place.
fn years(stored: &StoredStudy) -> Vec<YearView> {
    let mut years: BTreeMap<i32, BTreeMap<&str, CellView>> = BTreeMap::new();
    for fact in stored.facts.iter().filter(|f| stored.used.contains(&f.id)) {
        let (Some(kind), Ok(year)) = (
            YEARLY_KINDS.iter().find(|k| **k == fact.kind),
            fact.period.parse::<i32>(),
        ) else {
            continue;
        };
        let earlier = stored
            .facts
            .iter()
            .filter(|f| f.kind == fact.kind && f.period == fact.period)
            .filter(|f| f.revision < fact.revision)
            .cloned()
            .collect();
        years.entry(year).or_default().insert(
            kind,
            CellView {
                fact: fact.clone(),
                earlier,
            },
        );
    }
    years
        .into_iter()
        .map(|(year, mut cells)| YearView {
            year,
            cells: YEARLY_KINDS
                .iter()
                .map(|kind| (*kind, cells.remove(kind)))
                .collect(),
        })
        .collect()
}

/// The study in the shape of the engine's single construction path (`report::form`).
fn engine_study(stored: &StoredStudy, judgment: &Judgment, years: &[YearView]) -> Study {
    fn get<'a>(y: &'a YearView, kind: &str) -> Option<&'a Fact> {
        y.cells
            .iter()
            .find(|(k, _)| *k == kind)
            .and_then(|(_, c)| c.as_ref())
            .map(|c| &c.fact)
    }
    let optional = |y: &YearView, kind: &str| get(y, kind).map(|f| cell(Some(f)));
    let mut study = Study::new(
        stored.id,
        Uuid::nil(),
        stored.symbol.clone(),
        stored.quote_currency.clone(),
        judgment.clone(),
        steadyinvest_contract::Timestamp(stored.created_at.to_string()),
    );
    study.company_name = stored.company_name.clone();
    study.years = years
        .iter()
        .map(|y| YearData {
            year: y.year,
            sales: cell(get(y, "sales")),
            eps: cell(get(y, "eps")),
            high_price: cell(get(y, "high_price")),
            low_price: cell(get(y, "low_price")),
            dividend_per_share: optional(y, "dividend_per_share"),
            pre_tax_profit: optional(y, "pre_tax_profit"),
            book_value_per_share: optional(y, "book_value_per_share"),
        })
        .collect();
    study
}

/// The latest price and trailing earnings, described (AD-2: beside the judgments, never in them).
fn market_facts(price: Option<&Fact>, trailing: Option<&Fact>) -> MarketFacts {
    MarketFacts {
        price: price.map(|p| PriceFact {
            value: Money::from(p.value),
            currency: p.currency.clone(),
            provider: Some(p.provider.clone()),
            origin: PriceOrigin {
                source: Source::Provider,
                at: steadyinvest_contract::Timestamp(p.first_seen_at.to_string()),
                session_date: Some(p.period.clone()),
                freshness: Freshness::Current,
                aged: false,
            },
        }),
        trailing_eps: trailing.and_then(|t| {
            let (start, end) = t.period.split_once('/')?;
            Some(TrailingEpsFact {
                value: Money::from(t.value),
                currency: t.currency.clone(),
                provider: t.provider.clone(),
                period_start: start.to_string(),
                period_end: end.to_string(),
                at: steadyinvest_contract::Timestamp(t.first_seen_at.to_string()),
            })
        }),
    }
}

/// The figures of the engine for a study (E03-REQ-28): the facts the study uses, its judgments,
/// the latest price and trailing earnings. `None` when the facts cannot be brought into one frame.
pub fn figures(
    stored: &StoredStudy,
    judgment: &Judgment,
    years: &[YearView],
    price: Option<&Fact>,
    trailing: Option<&Fact>,
) -> Option<SsgOutputs> {
    let study = engine_study(stored, judgment, years);
    let facts = market_facts(price, trailing);
    match steadyinvest_report::form::build_frame(&study, &facts) {
        Ok(frame) => Some(frame.snapshot.outputs().clone()),
        Err(e) => {
            tracing::warn!(study = %stored.id, error = %e, "the facts of a study do not form a frame");
            None
        }
    }
}

impl Services {
    /// Create the study of a security, from the facts of its fetch or empty; or give the study it
    /// has (E03-REQ-16, 17, 19). Creating asks the provider nothing.
    pub async fn create_study(
        &self,
        caller: &Caller,
        request: &StudyRequest,
    ) -> Result<Opened, Refusal> {
        let member = caller.allowed(Permission::EditStudies)?.id;
        let symbol = checked_ticker(&request.ticker)?;
        let currency = checked_currency(request.currency.as_deref())?;
        let name = checked_name(request.company_name.as_deref())?;
        let judgment = serde_json::to_string(&empty_judgment())
            .map_err(|e| Refusal::Internal(e.to_string()))?;
        let new = NewStudy {
            symbol: &symbol,
            from_facts: !request.empty,
            quote_currency: currency.as_deref(),
            company_name: name.as_deref(),
            judgment: &judgment,
        };
        match self
            .store
            .create_study(&new, member, self.clock.now())
            .await?
        {
            Creation::Created(id) => {
                tracing::info!(study = %id, "a study is created");
                Ok(Opened { id, existed: false })
            }
            Creation::Existing(id) => Ok(Opened { id, existed: true }),
            Creation::UnknownSecurity => Err(Refusal::UnknownSecurity),
            Creation::NoCurrency => Err(Refusal::InvalidCurrency),
        }
    }

    /// Every study (E03-REQ-20).
    pub async fn studies(&self, caller: &Caller) -> Result<Vec<StudyLine>, Refusal> {
        caller.allowed(Permission::ReadStudies)?;
        Ok(self.store.studies().await?)
    }

    /// A study for reading, with the figures the server calculates (E03-REQ-21 to 28).
    pub async fn study(&self, caller: &Caller, id: Uuid) -> Result<StudyView, Refusal> {
        let member = caller.allowed(Permission::ReadStudies)?.id;
        let stored = self.store.study(id).await?.ok_or(Refusal::UnknownStudy)?;
        let judgment: Judgment = serde_json::from_str(&stored.revision.judgment)
            .map_err(|e| Refusal::Internal(format!("judgments of study {id}: {e}")))?;
        let years = years(&stored);
        let price = latest(&stored.facts, "price");
        let trailing_eps = latest(&stored.facts, "trailing_eps");
        let outputs = figures(
            &stored,
            &judgment,
            &years,
            price.as_ref(),
            trailing_eps.as_ref(),
        );
        let folded = self.store.folded(member, id).await?;
        Ok(StudyView {
            stored,
            judgment,
            years,
            price,
            trailing_eps,
            outputs,
            folded,
        })
    }

    /// Keep a section folded or open for this member (E03-REQ-22).
    pub async fn fold(
        &self,
        caller: &Caller,
        id: Uuid,
        section: i16,
        folded: bool,
    ) -> Result<(), Refusal> {
        let member = caller.allowed(Permission::ReadStudies)?.id;
        if !SECTIONS.contains(&section) {
            return Err(Refusal::UnknownSection);
        }
        self.store.study(id).await?.ok_or(Refusal::UnknownStudy)?;
        Ok(self.store.set_fold(member, id, section, folded).await?)
    }

    /// Fetch the latest price of a studied security with one paced request (E03-REQ-27). The
    /// study does not change: its price follows the market.
    pub async fn refresh_price(&self, caller: &Caller, id: Uuid) -> Result<(), Refusal> {
        let member = caller.allowed(Permission::EditStudies)?.id;
        let stored = self.store.study(id).await?.ok_or(Refusal::UnknownStudy)?;
        let key = self.provider_key()?;
        let now = self.clock.now();
        let from = jiff::tz::TimeZone::UTC
            .to_datetime(now - SignedDuration::from_hours(24 * REFRESH_DAYS))
            .date()
            .to_string();
        let symbol = &stored.symbol;
        // A venue that quotes in hundredths: without the unit a fetch learned, the close could be
        // stored 100 times too high (AD-11). The quote is refused before asking.
        if stored.listing_subunit.is_none()
            && steadyinvest_ingestion::ticker::hundredths_venue(symbol)
        {
            return Err(Refusal::UnknownSecurity);
        }
        let work = fetch_close(
            &self.eodhd,
            symbol,
            Some(&key),
            stored.listing_subunit.as_deref(),
            &from,
        );
        let dated = self.within_wait(symbol, &key, work).await?;
        let Some((close, session)) = dated.and_then(|d| {
            let session = d.session_date?;
            jiff::civil::Date::strptime("%Y-%m-%d", &session).ok()?;
            Some((d.close, session))
        }) else {
            return Err(Refusal::NoRecentPrice);
        };
        let fact = NewFact {
            kind: "price".to_string(),
            period: session,
            value: close,
            currency: stored.quote_currency.clone(),
        };
        if !self
            .store
            .record_facts(symbol, &[fact], self.eodhd.tag(), Some(member), now)
            .await?
        {
            return Err(Refusal::UnknownSecurity);
        }
        Ok(())
    }
}
