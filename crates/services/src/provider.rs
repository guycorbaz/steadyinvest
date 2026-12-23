//! The data provider: its key, the fetch of a company and the watchlist (E03-REQ-01 to 15).

use crate::splits::{from_store, to_store};
use crate::{Caller, Permission, Refusal, Services};
use std::future::Future;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use steadyinvest_ingestion::{
    FetchedFinancials, IngestionError, ProviderError, fetch_company, watch_departures,
};
use steadyinvest_store::{Fact, FeedSplit, NewFact, Profile, WatchChange, WatchLine};

/// A key holds letters, digits, dots, hyphens and underscores: it goes into a request address.
const KEY_MAX: usize = 200;
pub(crate) const TICKER_MAX: usize = 30;
/// Shorter than the 30 seconds the server gives a request (`server::routes::REQUEST_WAIT`).
const FETCH_WAIT: std::time::Duration = std::time::Duration::from_secs(25);

/// What an administrator sees of the key: only whether there is one (E03-REQ-02).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ProviderState {
    pub key_saved: bool,
}

/// A fetched company, as the member sees it before following it (E03-REQ-05).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Company {
    pub symbol: String,
    pub profile: Profile,
    /// Its study, when it has one: the page opens it instead of creating another (E03-REQ-16).
    pub study: Option<uuid::Uuid>,
}

/// Why a fetch failed, as the member reads it (E03-REQ-07).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProviderRefusal {
    /// The provider refuses the key.
    Key,
    /// The key is valid, but the plan does not cover this request.
    Plan,
    /// The usage limit of the account is reached.
    Limit,
}

impl ProviderRefusal {
    pub fn code(self) -> &'static str {
        match self {
            Self::Key => "key",
            Self::Plan => "plan",
            Self::Limit => "limit",
        }
    }
}

fn checked_key(key: &str) -> Result<&str, Refusal> {
    let key = key.trim();
    let plain = |c: char| c.is_ascii_alphanumeric() || ".-_".contains(c);
    if key.is_empty() || key.len() > KEY_MAX || !key.chars().all(plain) {
        return Err(Refusal::InvalidProviderKey);
    }
    Ok(key)
}

/// A symbol with its exchange suffix, such as `NESN.SW`, in capitals. It goes into a request
/// address: anything else is refused before any request.
pub(crate) fn checked_ticker(ticker: &str) -> Result<String, Refusal> {
    let ticker = ticker.trim().to_ascii_uppercase();
    let plain = |c: char| c.is_ascii_alphanumeric() || ".-_".contains(c);
    let well_formed = ticker.rsplit_once('.').is_some_and(|(code, exchange)| {
        !code.is_empty()
            && code.chars().all(plain)
            && !code.starts_with('.')
            && !exchange.is_empty()
            && exchange.chars().all(|c| c.is_ascii_alphabetic())
    });
    if !well_formed || ticker.len() > TICKER_MAX {
        return Err(Refusal::InvalidTicker);
    }
    Ok(ticker)
}

/// The text of a failure, without the key: EODHD puts it in the request address (AD-17).
pub(crate) fn without_key(text: &str, key: &str) -> String {
    text.replace(key, "[key]")
}

/// The reason a member reads. The details go to the log, without the key.
pub(crate) fn refusal(error: &IngestionError, key: &str, ticker: &str) -> Refusal {
    let detail = without_key(&error.to_string(), key);
    tracing::warn!(
        ticker,
        error = %detail,
        "a fetch from the data provider failed"
    );
    match error {
        IngestionError::Normalize(_) => Refusal::ProviderAnswer,
        IngestionError::Provider(e) => match e.root_cause() {
            // A split history that is not found belongs to a ticker that was: not "unknown".
            ProviderError::TickerNotFound { .. }
                if !matches!(e, ProviderError::SplitHistory { .. }) =>
            {
                Refusal::UnknownTicker
            }
            ProviderError::InvalidOrAbsentKey => Refusal::ProviderRefused(ProviderRefusal::Key),
            ProviderError::Forbidden { .. } => Refusal::ProviderRefused(ProviderRefusal::Plan),
            ProviderError::Quota { .. } => Refusal::ProviderRefused(ProviderRefusal::Limit),
            ProviderError::Budget => Refusal::BudgetReached,
            ProviderError::NotCounted { .. } => Refusal::Internal(detail),
            ProviderError::Network { .. }
            | ProviderError::TimedOut
            | ProviderError::Status { .. } => Refusal::ProviderUnreachable,
            _ => Refusal::ProviderAnswer,
        },
    }
}

/// Each fact of a fetch with its period and currency (AD-3). Statement figures are in the
/// currency of their year's statements, prices in the quote currency. An absent value stores
/// nothing.
pub(crate) fn facts(fetched: &FetchedFinancials) -> Vec<NewFact> {
    let quote = &fetched.native_currency;
    let mut facts = Vec::new();
    for year in &fetched.canonical.years {
        let statement = fetched
            .reported_currencies
            .iter()
            .find(|(y, _)| *y == year.year)
            .map_or(quote, |(_, c)| c);
        for (kind, value, currency) in [
            ("sales", year.sales, statement),
            ("eps", year.eps, statement),
            ("high_price", year.high_price, quote),
            ("low_price", year.low_price, quote),
            ("dividend_per_share", year.dividend_per_share, statement),
            ("pre_tax_profit", year.pre_tax_profit, statement),
            ("book_value_per_share", year.book_value_per_share, statement),
        ] {
            if let Some(value) = value {
                facts.push(NewFact {
                    kind: kind.to_string(),
                    period: year.year.to_string(),
                    value,
                    currency: currency.clone(),
                });
            }
        }
    }
    // A price without its session date cannot be placed: it is not stored.
    let session = fetched
        .latest_session_date
        .as_deref()
        .filter(|d| jiff::civil::Date::strptime("%Y-%m-%d", d).is_ok());
    if let (Some(value), Some(session)) = (fetched.latest_price, session) {
        facts.push(NewFact {
            kind: "price".to_string(),
            period: session.to_string(),
            value,
            currency: quote.clone(),
        });
    }
    if let Ok(eps) = &fetched.trailing_eps {
        let period = format!("{}/{}", eps.period_start, eps.period_end);
        facts.push(NewFact {
            kind: "trailing_eps".to_string(),
            period: period.clone(),
            value: eps.value,
            currency: eps.currency.clone(),
        });
        // E01-REQ-30, 31 (ssg-1.8.0) — the sales of the same twelve months, in the same step: no
        // trailing sales are written when the trailing EPS cannot be, so both end on one day.
        facts.push(NewFact {
            kind: "trailing_sales".to_string(),
            period,
            value: eps.sales,
            currency: eps.currency.clone(),
        });
    }
    facts
}

impl Services {
    pub fn provider_state(&self, caller: &Caller) -> Result<ProviderState, Refusal> {
        caller.allowed(Permission::ManageProvider)?;
        // The page opens even when the file cannot be read. Saving then gives the reason.
        let key = self.provider_key.read().ok().flatten();
        Ok(ProviderState {
            key_saved: key.is_some(),
        })
    }

    /// Kept in the private folder, never in the database (E03-REQ-01, E03-REQ-03).
    pub async fn save_provider_key(&self, caller: &Caller, key: &str) -> Result<(), Refusal> {
        caller.allowed(Permission::ManageProvider)?;
        let key = checked_key(key)?;
        let _one = self.one_secret_change.acquire().await;
        self.provider_key.save(key)?;
        tracing::info!("the key of the data provider is saved");
        Ok(())
    }

    /// The saved key, or the reason there is none.
    pub(crate) fn provider_key(&self) -> Result<String, Refusal> {
        self.provider_key.read()?.ok_or(Refusal::NoProviderKey)
    }

    /// Run requests to the provider within the server's own limit for a request: past it, the
    /// member gets a reason, not a bare time-out. A request cut here still counts for the pause.
    /// Whether one request of THIS work had left tells a queue of other fetches from a provider
    /// that is slow.
    pub(crate) async fn within_wait<T>(
        &self,
        symbol: &str,
        key: &str,
        work: impl Future<Output = Result<T, IngestionError>>,
    ) -> Result<T, Refusal> {
        let departed = Arc::new(AtomicBool::new(false));
        tokio::time::timeout(FETCH_WAIT, watch_departures(departed.clone(), work))
            .await
            .map_err(|_| {
                let departed = departed.load(Ordering::SeqCst);
                tracing::warn!(
                    ticker = symbol,
                    departed,
                    "a fetch from the data provider took too long"
                );
                if departed {
                    Refusal::ProviderUnreachable
                } else {
                    Refusal::ProviderBusy
                }
            })?
            .map_err(|e| refusal(&e, key, symbol))
    }

    /// Fetch a company and store its facts (E03-REQ-04 to 09). One fetch asks once for the
    /// fundamentals; following the company or creating its study afterwards asks the provider
    /// nothing.
    pub async fn look_up(&self, caller: &Caller, ticker: &str) -> Result<Company, Refusal> {
        let member = caller.allowed(Permission::FollowSecurities)?.id;
        let symbol = checked_ticker(ticker)?;
        let key = self.provider_key()?;
        let provider = self.provider_for_members();
        let fetching = fetch_company(&provider, &symbol, Some(&key));
        let company = self.within_wait(&symbol, &key, fetching).await?;
        let feed = to_store(company.splits());
        let now = self.clock.now();
        // The splits of the feed count from their date in universal time, as in the runs and the
        // store (`splits::utc_day`): the provider's day, not the installation's.
        let today = crate::calls::provider_day(now);
        // The new entries of the feed wait: only the splits stored as history or confirmed rebase
        // the yearly highs and lows (E04-REQ-26).
        let figures = |accepted: &[FeedSplit]| {
            let fetched = company
                .canonical(&from_store(accepted), today)
                .map_err(|e| refusal(&e, &key, &symbol))?;
            let profile = Profile {
                name: fetched.company.name.clone(),
                exchange: fetched.company.exchange.clone(),
                quote_currency: fetched.native_currency.clone(),
                statement_currency: fetched.statement_currency.clone(),
                provider: fetched.provider.to_string(),
                listing_subunit: fetched.listing_subunit.clone(),
            };
            Ok::<_, Refusal>((profile, facts(&fetched)))
        };
        let tag = company.provider();
        let (_, profile) = self
            .store
            .record_company(&symbol, Some(&feed), tag, Some(member), now, figures)
            .await?;
        let study = self.store.study_of(&symbol).await?;
        Ok(Company {
            symbol,
            profile,
            study,
        })
    }

    /// Add a fetched security to the watchlist, with the member's name and the date (E03-REQ-11).
    pub async fn follow(&self, caller: &Caller, ticker: &str) -> Result<(), Refusal> {
        self.watch(caller, ticker, true).await
    }

    /// Hide a security on the watchlist, with a record naming the member. Its study and its facts
    /// stay as they are (E03-REQ-14, E03-REQ-15).
    pub async fn stop_following(&self, caller: &Caller, ticker: &str) -> Result<(), Refusal> {
        self.watch(caller, ticker, false).await
    }

    async fn watch(&self, caller: &Caller, ticker: &str, follow: bool) -> Result<(), Refusal> {
        let member = caller.allowed(Permission::FollowSecurities)?.id;
        let symbol = checked_ticker(ticker)?;
        let now = self.clock.now();
        match self.store.watch(&symbol, member, follow, now).await? {
            WatchChange::Done | WatchChange::Unchanged => Ok(()),
            WatchChange::UnknownSecurity => Err(Refusal::UnknownSecurity),
        }
    }

    /// Every revision of every stored fact of a security (E03-REQ-09, E03-REQ-10).
    pub async fn facts(&self, caller: &Caller, ticker: &str) -> Result<Vec<Fact>, Refusal> {
        caller.allowed(Permission::ReadStudies)?;
        Ok(self.store.facts(&checked_ticker(ticker)?).await?)
    }

    /// Who added a security to the watchlist or removed it there: name, `follow` or `remove`, and
    /// the moment (E03-REQ-14).
    pub async fn watchlist_history(
        &self,
        caller: &Caller,
        ticker: &str,
    ) -> Result<Vec<(String, String, jiff::Timestamp)>, Refusal> {
        caller.allowed(Permission::ReadStudies)?;
        Ok(self
            .store
            .watchlist_history(&checked_ticker(ticker)?)
            .await?)
    }

    /// The followed securities, with their latest price and its date (E03-REQ-12, E03-REQ-13).
    pub async fn watchlist(&self, caller: &Caller) -> Result<Vec<WatchLine>, Refusal> {
        caller.allowed(Permission::ReadStudies)?;
        Ok(self.store.watchlist().await?)
    }

    /// The followed securities as the watchlist shows them: each with the age of its price,
    /// counted in the installation's zone, and its last update (E04-REQ-42, 49 to 51).
    pub async fn watched(&self, caller: &Caller) -> Result<Watched, Refusal> {
        let lines = self.watchlist(caller).await?;
        let mut updates = self.last_updates(caller).await?;
        let waiting = self.new_data_of_studies().await?;
        let days = self.days().await?;
        let today = days.of(self.clock.now());
        let lines = lines
            .into_iter()
            .map(|line| WatchedLine {
                stale: line
                    .price
                    .as_ref()
                    .is_some_and(|p| crate::session_is_stale(&p.session_date, today)),
                last_update: updates.remove(&line.symbol).unwrap_or_default(),
                new_data: line
                    .study
                    .is_some_and(|study| waiting.get(&study).is_some_and(|d| d.waiting())),
                line,
            })
            .collect();
        Ok(Watched { lines, days })
    }

    /// Where the price stood at the latest validation of each validated study: its zone, or
    /// outside the forecast range (E03-REQ-13). A study without a validation is not listed.
    pub async fn validated_positions(
        &self,
        caller: &Caller,
    ) -> Result<std::collections::HashMap<uuid::Uuid, Option<&'static str>>, Refusal> {
        caller.allowed(Permission::ReadStudies)?;
        self.store
            .last_validations()
            .await?
            .into_iter()
            .map(|(study, json)| {
                let verdict: steadyinvest_contract::FrozenVerdict = serde_json::from_str(&json)
                    .map_err(|e| Refusal::Internal(format!("verdict of a validation: {e}")))?;
                Ok((study, crate::form::verdict_position(&verdict)))
            })
            .collect()
    }
}

/// A line of the watchlist as members read it.
#[derive(Debug, Clone)]
pub struct WatchedLine {
    pub line: WatchLine,
    /// The session of its price is more than 7 calendar days before today (E04-REQ-50).
    pub stale: bool,
    pub last_update: crate::LastUpdate,
    /// Its study has new data waiting (E04-REQ-68).
    pub new_data: bool,
}

/// The watchlist, with the zone in which its days are counted.
#[derive(Debug, Clone)]
pub struct Watched {
    pub lines: Vec<WatchedLine>,
    pub days: crate::Days,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_ticker_needs_its_exchange_and_plain_characters() {
        assert_eq!(checked_ticker(" nesn.sw ").unwrap(), "NESN.SW");
        assert_eq!(checked_ticker("BRK-B.US").unwrap(), "BRK-B.US");
        for bad in [
            "NESN",
            ".SW",
            "NESN.",
            "NESN.S1",
            "NESN.SW?x=1",
            "../NESN.SW",
            "NE SN.SW",
            "",
            "NESN.SW/eod",
        ] {
            assert!(
                matches!(checked_ticker(bad), Err(Refusal::InvalidTicker)),
                "{bad}"
            );
        }
        let long = format!("{}.SW", "A".repeat(TICKER_MAX));
        assert!(checked_ticker(&long).is_err());
    }

    #[test]
    fn a_key_holds_only_what_an_address_carries_as_it_is() {
        assert_eq!(checked_key(" 0a1b2c.3d4e5f ").unwrap(), "0a1b2c.3d4e5f");
        for bad in ["", "   ", "a&fmt=xml", "a b", "a/b", "clé"] {
            assert!(
                matches!(checked_key(bad), Err(Refusal::InvalidProviderKey)),
                "{bad}"
            );
        }
        assert!(checked_key(&"a".repeat(KEY_MAX + 1)).is_err());
    }

    /// Every refusal names itself: a split history that is missing is not an unknown ticker.
    #[test]
    fn each_failure_gets_its_own_reason() {
        let failed = |e: ProviderError| refusal(&IngestionError::Provider(e), "k", "NESN.SW");
        let missing = || ProviderError::TickerNotFound {
            ticker: "NESN.SW".to_string(),
        };
        assert!(matches!(failed(missing()), Refusal::UnknownTicker));
        let splits = ProviderError::SplitHistory {
            cause: Box::new(missing()),
        };
        assert!(matches!(failed(splits), Refusal::ProviderAnswer));
        let limit = ProviderError::SplitHistory {
            cause: Box::new(ProviderError::Quota {
                retry_after_secs: None,
            }),
        };
        assert!(matches!(
            failed(limit),
            Refusal::ProviderRefused(ProviderRefusal::Limit)
        ));
    }

    #[test]
    fn the_key_is_taken_out_of_a_failure_text() {
        let text = "error sending request for url (https://eodhd.com/api/x?api_token=SECRET1)";
        assert_eq!(
            without_key(text, "SECRET1"),
            "error sending request for url (https://eodhd.com/api/x?api_token=[key])"
        );
    }
}
