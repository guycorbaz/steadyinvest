//! Refusals as the web application reads them: a code and its values, never a sentence.

use axum::Json;
use axum::http::header::RETRY_AFTER;
use axum::http::{HeaderValue, StatusCode};
use axum::response::{IntoResponse, Response};
use serde_json::{Value, json};
use steadyinvest_services::{Fault, Refusal};

/// Carried beside the response of a refusal, for the log of the agents.
#[derive(Clone, Copy)]
pub(crate) struct RefusalCode(pub(crate) &'static str);

pub(crate) struct Answer {
    status: StatusCode,
    code: &'static str,
    params: Value,
}

impl Answer {
    pub(crate) fn new(status: StatusCode, code: &'static str) -> Self {
        Self {
            status,
            code,
            params: json!({}),
        }
    }

    pub(crate) fn with(self, params: Value) -> Self {
        Self { params, ..self }
    }

    pub(crate) fn not_signed_in() -> Self {
        Self::new(StatusCode::UNAUTHORIZED, "not_signed_in")
    }

    pub(crate) fn other_address(own: &str) -> Self {
        Self::new(StatusCode::FORBIDDEN, "other_address").with(json!({ "address": own }))
    }

    /// The code and its values, as the body of the answer holds them.
    pub(crate) fn body(&self) -> Value {
        json!({ "code": self.code, "params": self.params })
    }

    pub(crate) fn code(&self) -> &'static str {
        self.code
    }

    pub(crate) fn invalid_request() -> Self {
        Self::new(StatusCode::BAD_REQUEST, "invalid_request")
    }
}

impl From<Refusal> for Answer {
    fn from(refusal: Refusal) -> Self {
        let bad = |code| Self::new(StatusCode::UNPROCESSABLE_ENTITY, code);
        match refusal {
            Refusal::WrongSignIn => Self::new(StatusCode::UNAUTHORIZED, "wrong_sign_in"),
            Refusal::TooManyAttempts { minutes } => {
                Self::new(StatusCode::TOO_MANY_REQUESTS, "too_many_attempts")
                    .with(json!({ "minutes": minutes }))
            }
            Refusal::Busy => Self::new(StatusCode::SERVICE_UNAVAILABLE, "busy"),
            Refusal::WrongSetupCode => Self::new(StatusCode::FORBIDDEN, "wrong_setup_code"),
            Refusal::AlreadySetUp => Self::new(StatusCode::CONFLICT, "already_set_up"),
            Refusal::InvalidName { max } => bad("invalid_name").with(json!({ "max": max })),
            Refusal::PasswordTooShort { min } => {
                bad("password_too_short").with(json!({ "min": min }))
            }
            Refusal::PasswordTooLong { max } => {
                bad("password_too_long").with(json!({ "max": max }))
            }
            Refusal::PasswordChangeNeeded => {
                Self::new(StatusCode::FORBIDDEN, "password_change_needed")
            }
            Refusal::SessionEnded => Self::not_signed_in(),
            Refusal::WrongPassword => bad("wrong_password"),
            Refusal::SamePassword => bad("same_password"),
            Refusal::NameTaken => Self::new(StatusCode::CONFLICT, "name_taken"),
            Refusal::UnknownMember => Self::new(StatusCode::NOT_FOUND, "unknown_member"),
            Refusal::LastAdministrator => Self::new(StatusCode::CONFLICT, "last_administrator"),
            Refusal::InvalidServer => bad("invalid_server"),
            Refusal::InvalidAddress => bad("invalid_address"),
            Refusal::NoMailSettings => bad("no_mail_settings"),
            Refusal::NoMailPassword => bad("no_mail_password"),
            Refusal::InvalidProviderKey => bad("invalid_provider_key"),
            Refusal::NoProviderKey => bad("no_provider_key"),
            Refusal::InvalidTicker => bad("invalid_ticker"),
            Refusal::UnknownTicker => Self::new(StatusCode::NOT_FOUND, "unknown_ticker"),
            Refusal::ProviderRefused(reason) => {
                bad("provider_refused").with(json!({ "reason": reason.code() }))
            }
            Refusal::BudgetReached => Self::new(StatusCode::CONFLICT, "budget_reached"),
            Refusal::DailyBudgetReached { used, budget } => {
                Self::new(StatusCode::CONFLICT, "daily_budget_reached")
                    .with(json!({ "used": used, "budget": budget }))
            }
            Refusal::InvalidBudget { max } => bad("invalid_budget").with(json!({ "max": max })),
            Refusal::InvalidRunPause { min, max } => {
                bad("invalid_run_pause").with(json!({ "min": min, "max": max }))
            }
            // Fluent selects on words: an unknown kind and "no" fall to the plain sentence.
            Refusal::RunGoing { kind, covers } => Self::new(StatusCode::CONFLICT, "run_going")
                .with(json!({
                    "kind": kind.unwrap_or("unknown"),
                    "covers": covers.code(),
                })),
            Refusal::EmptySelection => bad("empty_selection"),
            Refusal::NoWaitingSplit => Self::new(StatusCode::CONFLICT, "no_waiting_split"),
            Refusal::AnnouncedSplit => Self::new(StatusCode::CONFLICT, "announced_split"),
            Refusal::SplitInUse => Self::new(StatusCode::CONFLICT, "split_in_use"),
            Refusal::SplitBesideAnother { date, ratio } => {
                Self::new(StatusCode::CONFLICT, "split_beside_another")
                    .with(json!({ "date": date, "ratio": ratio }))
            }
            Refusal::SplitNotRestated => Self::new(StatusCode::CONFLICT, "split_not_restated"),
            Refusal::SplitReviewFirst => Self::new(StatusCode::CONFLICT, "split_review_first"),
            Refusal::SplitFigureMissing { figure, year } => {
                Self::new(StatusCode::CONFLICT, "split_figure_missing")
                    .with(json!({ "figure": figure, "year": year }))
            }
            Refusal::SplitChanged => Self::new(StatusCode::CONFLICT, "split_changed"),
            Refusal::InvalidTime => bad("invalid_time"),
            Refusal::InvalidTimeZone => bad("invalid_time_zone"),
            Refusal::ProviderUnreachable => {
                Self::new(StatusCode::BAD_GATEWAY, "provider_unreachable")
            }
            Refusal::ProviderBusy => Self::new(StatusCode::SERVICE_UNAVAILABLE, "provider_busy"),
            Refusal::ProviderAnswer => Self::new(StatusCode::BAD_GATEWAY, "provider_answer"),
            Refusal::UnknownSecurity => Self::new(StatusCode::NOT_FOUND, "unknown_security"),
            Refusal::NotFollowed => Self::new(StatusCode::CONFLICT, "not_followed"),
            Refusal::UnknownStudy => Self::new(StatusCode::NOT_FOUND, "unknown_study"),
            Refusal::NotFound => Self::new(StatusCode::NOT_FOUND, "not_found"),
            Refusal::InvalidInput { name } => {
                Self::invalid_request().with(json!({ "input": name }))
            }
            Refusal::UnknownInput { name } => {
                Self::invalid_request().with(json!({ "input": name }))
            }
            Refusal::TooManyOpenProposals { max } => {
                Self::new(StatusCode::CONFLICT, "too_many_open_proposals")
                    .with(json!({ "max": max }))
            }
            Refusal::AlreadyProposed => Self::new(StatusCode::CONFLICT, "already_proposed"),
            Refusal::UnknownProposal => Self::new(StatusCode::NOT_FOUND, "unknown_proposal"),
            Refusal::AlreadyDecided { by, accepted } => {
                Self::new(StatusCode::CONFLICT, "already_decided").with(json!({
                    "name": by,
                    "decision": if accepted { "accepted" } else { "rejected" },
                }))
            }
            Refusal::UnknownSection => bad("unknown_section"),
            Refusal::InvalidBankAccountName { max } => {
                bad("invalid_bank_account_name").with(json!({ "max": max }))
            }
            Refusal::BankAccountNameTaken => {
                Self::new(StatusCode::CONFLICT, "bank_account_name_taken")
            }
            Refusal::InvalidBankAccountCurrency => bad("invalid_bank_account_currency"),
            Refusal::UnknownBankAccount => Self::new(StatusCode::NOT_FOUND, "unknown_bank_account"),
            Refusal::BankAccountNeeded => bad("bank_account_needed"),
            Refusal::InvalidAmount { decimals } => {
                bad("invalid_amount").with(json!({ "decimals": decimals }))
            }
            Refusal::InvalidDate => bad("invalid_date"),
            Refusal::FutureDate { today } => bad("future_date").with(json!({ "today": today })),
            Refusal::MemberNeeded => bad("member_needed"),
            Refusal::UnknownContributor => bad("unknown_contributor"),
            Refusal::SameBankAccount => bad("same_bank_account"),
            Refusal::TransferAmountsDiffer => bad("transfer_amounts_differ"),
            Refusal::InvalidReason { max } => bad("invalid_reason").with(json!({ "max": max })),
            Refusal::UnknownEntry => Self::new(StatusCode::NOT_FOUND, "unknown_entry"),
            Refusal::AlreadyReversed { by, at, corrected } => {
                Self::new(StatusCode::CONFLICT, "already_reversed").with(json!({
                    "name": by,
                    "at": at,
                    "decision": if corrected { "corrected" } else { "cancelled" },
                }))
            }
            Refusal::EntryKindDiffers => bad("entry_kind_differs"),
            Refusal::InvalidQuantity { decimals } => {
                bad("invalid_quantity").with(json!({ "decimals": decimals }))
            }
            Refusal::InvalidPrice => bad("invalid_price"),
            Refusal::InvalidFees { decimals } => {
                bad("invalid_fees").with(json!({ "decimals": decimals }))
            }
            Refusal::InvalidRate => bad("invalid_rate"),
            Refusal::InvalidCost { decimals } => {
                bad("invalid_cost").with(json!({ "decimals": decimals }))
            }
            Refusal::OpeningCostsDiffer => bad("opening_costs_differ"),
            Refusal::RateNeeded { currency, date } => {
                bad("rate_needed").with(json!({ "currency": currency, "date": date }))
            }
            Refusal::RateStored { rate, session } => Self::new(StatusCode::CONFLICT, "rate_stored")
                .with(json!({ "rate": rate, "session": session })),
            Refusal::SettledTooSmall => bad("settled_too_small"),
            Refusal::SettledDiffers { proposed } => {
                bad("settled_differs").with(json!({ "proposed": proposed }))
            }
            Refusal::QuoteCurrenciesMixed { on, currencies } => {
                Self::new(StatusCode::CONFLICT, "quote_currencies_mixed")
                    .with(json!({ "on": on, "currencies": currencies }))
            }
            Refusal::QuoteCurrencyChanged { currency } => {
                Self::new(StatusCode::CONFLICT, "quote_currency_changed")
                    .with(json!({ "currency": currency }))
            }
            Refusal::MoreThanHeld { on, held } => Self::new(StatusCode::CONFLICT, "more_than_held")
                .with(json!({ "on": on, "held": held })),
            Refusal::MoreThanHeldSplitWaiting {
                on,
                held,
                split_date,
                ratio,
            } => Self::new(StatusCode::CONFLICT, "more_than_held_split_waiting").with(json!({
                "on": on,
                "held": held,
                "split_date": split_date,
                "ratio": ratio,
            })),
            Refusal::SplitLeavesBelowZero {
                account,
                on,
                missing,
            } => Self::new(StatusCode::CONFLICT, "split_leaves_below_zero")
                .with(json!({ "account": account, "on": on, "missing": missing })),
            Refusal::NotHeld { symbol, on } => Self::new(StatusCode::CONFLICT, "not_held")
                .with(json!({ "symbol": symbol, "on": on })),
            Refusal::InvalidGross { decimals } => {
                bad("invalid_gross").with(json!({ "decimals": decimals }))
            }
            Refusal::InvalidWithheld { decimals } => {
                bad("invalid_withheld").with(json!({ "decimals": decimals }))
            }
            Refusal::InvalidCountry => bad("invalid_country"),
            Refusal::ExDateAfterPayDate => bad("ex_date_after_pay_date"),
            Refusal::InvalidDescription { max } => {
                bad("invalid_description").with(json!({ "max": max }))
            }
            Refusal::UnknownDividend => Self::new(StatusCode::NOT_FOUND, "unknown_dividend"),
            Refusal::InvalidStopPercentage { decimals } => {
                bad("invalid_stop_percentage").with(json!({ "decimals": decimals }))
            }
            Refusal::NotHeldNow => Self::new(StatusCode::CONFLICT, "not_held_now"),
            Refusal::NoStop => Self::new(StatusCode::CONFLICT, "no_stop"),
            Refusal::StopNotReversible => Self::new(StatusCode::CONFLICT, "stop_not_reversible"),
            Refusal::NoChange => Self::new(StatusCode::CONFLICT, "no_change"),
            Refusal::SettledAboveNet { max } => {
                bad("settled_above_net").with(json!({ "max": max }))
            }
            Refusal::PurchaseNeeded { symbol, on } => {
                Self::new(StatusCode::CONFLICT, "purchase_needed")
                    .with(json!({ "symbol": symbol, "on": on }))
            }
            Refusal::DividendRefunded { number } => {
                Self::new(StatusCode::CONFLICT, "dividend_refunded")
                    .with(json!({ "number": number }))
            }
            Refusal::CommandKeyUsed => Self::new(StatusCode::CONFLICT, "command_key_used"),
            Refusal::InvalidCurrency => bad("invalid_currency"),
            Refusal::StudyLocked { by, since } => Self::new(StatusCode::CONFLICT, "study_locked")
                .with(json!({ "name": by, "since": since })),
            Refusal::NoLock => Self::new(StatusCode::CONFLICT, "no_lock"),
            Refusal::StaleVersion => Self::new(StatusCode::CONFLICT, "stale_version"),
            Refusal::InvalidEntry => bad("invalid_entry"),
            Refusal::InvalidNumber => bad("invalid_number"),
            Refusal::RationaleTooLong { max } => {
                bad("rationale_too_long").with(json!({ "max": max }))
            }
            Refusal::NothingToUndo => Self::new(StatusCode::CONFLICT, "nothing_to_undo"),
            Refusal::NoProposal => Self::new(StatusCode::CONFLICT, "no_proposal"),
            Refusal::NotWaiting => Self::new(StatusCode::CONFLICT, "not_waiting"),
            Refusal::SplitWaiting => Self::new(StatusCode::CONFLICT, "split_waiting"),
            Refusal::NewDataWaiting => Self::new(StatusCode::CONFLICT, "new_data_waiting"),
            Refusal::NothingToConfirm => Self::new(StatusCode::CONFLICT, "nothing_to_confirm"),
            Refusal::CheckedCell => Self::new(StatusCode::CONFLICT, "checked_cell"),
            Refusal::OutsideWindow => Self::new(StatusCode::UNPROCESSABLE_ENTITY, "outside_window"),
            Refusal::EmptyNote => bad("empty_note"),
            Refusal::NoteTooLong { max } => bad("note_too_long").with(json!({ "max": max })),
            Refusal::UnknownNote => Self::new(StatusCode::NOT_FOUND, "unknown_note"),
            Refusal::NoteCorrected => Self::new(StatusCode::CONFLICT, "note_corrected"),
            Refusal::NoOpenConcern => Self::new(StatusCode::CONFLICT, "no_open_concern"),
            Refusal::UnknownRevision => Self::new(StatusCode::NOT_FOUND, "unknown_revision"),
            Refusal::StudyArchived => Self::new(StatusCode::CONFLICT, "study_archived"),
            Refusal::NotArchived => Self::new(StatusCode::CONFLICT, "not_archived"),
            Refusal::SecurityHeld => Self::new(StatusCode::CONFLICT, "security_held"),
            Refusal::ArchiveLocked { by } => {
                Self::new(StatusCode::CONFLICT, "archive_locked").with(json!({ "name": by }))
            }
            Refusal::ArchiveReasonTooLong { max } => {
                bad("archive_reason_too_long").with(json!({ "max": max }))
            }
            Refusal::StudyDeletionNotAllowed => {
                Self::new(StatusCode::FORBIDDEN, "study_deletion_not_allowed")
            }
            Refusal::SecurityHeldDeletion => {
                Self::new(StatusCode::CONFLICT, "security_held_deletion")
            }
            Refusal::DeletionLocked { by } => {
                Self::new(StatusCode::CONFLICT, "deletion_locked").with(json!({ "name": by }))
            }
            Refusal::DeletionSymbolMismatch { symbol } => {
                bad("deletion_symbol_mismatch").with(json!({ "symbol": symbol }))
            }
            Refusal::StudyArchivedConfirm { symbols } => {
                Self::new(StatusCode::CONFLICT, "study_archived_confirm")
                    .with(json!({ "symbols": symbols }))
            }
            Refusal::ValidationBlocked(blockers) => {
                let blockers: Vec<Value> = blockers.iter().map(|b| b.json()).collect();
                Self::new(StatusCode::CONFLICT, "validation_blocked")
                    .with(json!({ "blockers": blockers }))
            }
            Refusal::BackupRunning => Self::new(StatusCode::CONFLICT, "backup_running"),
            Refusal::UnknownBackup => Self::new(StatusCode::NOT_FOUND, "unknown_backup"),
            Refusal::Backup(e) => {
                tracing::error!(error = %e, "backup failed");
                bad("backup_failed").with(json!({ "reason": e.to_string() }))
            }
            Refusal::PrivateFolder(e) => {
                tracing::error!(error = %e, "the private folder cannot be used");
                Self::new(StatusCode::INTERNAL_SERVER_ERROR, "private_folder")
            }
            Refusal::Mail(e) => {
                // The reason may hold an e-mail address: it goes to the administrator, not to the log.
                tracing::warn!(fault = ?e.fault, "an e-mail did not leave");
                match e.fault {
                    Fault::Unreachable => bad("mail_unreachable"),
                    Fault::Encryption => bad("mail_encryption"),
                    Fault::SignIn => bad("mail_sign_in"),
                    Fault::Refused => bad("mail_refused"),
                }
                .with(json!({ "reason": e.reason }))
            }
            Refusal::NotAllowed => Self::new(StatusCode::FORBIDDEN, "not_allowed"),
            Refusal::KeyRevoked => Self::new(StatusCode::UNAUTHORIZED, "key_revoked"),
            Refusal::MemberClosed => Self::new(StatusCode::FORBIDDEN, "member_closed"),
            Refusal::TooManyRequests { seconds } => {
                Self::new(StatusCode::TOO_MANY_REQUESTS, "too_many_requests")
                    .with(json!({ "seconds": seconds }))
            }
            Refusal::KeyNameTaken => Self::new(StatusCode::CONFLICT, "key_name_taken"),
            Refusal::UnknownKey => Self::new(StatusCode::NOT_FOUND, "unknown_key"),
            // The detail is for the log. The browser learns only that the server failed.
            Refusal::Store(e) if e.is_unreachable() => {
                tracing::error!(error = %e, "the database does not answer");
                Self::new(StatusCode::SERVICE_UNAVAILABLE, "database_unreachable")
            }
            Refusal::Store(e) => {
                tracing::error!(error = %e, "request failed");
                Self::new(StatusCode::INTERNAL_SERVER_ERROR, "internal")
            }
            Refusal::Internal(e) => {
                tracing::error!(error = %e, "request failed");
                Self::new(StatusCode::INTERNAL_SERVER_ERROR, "internal")
            }
        }
    }
}

impl IntoResponse for Answer {
    fn into_response(self) -> Response {
        let body = self.body();
        let mut response = (self.status, Json(body)).into_response();
        response.extensions_mut().insert(RefusalCode(self.code));
        // `too_many_requests` says when to come back in the way that HTTP clients read too.
        if let Some(seconds) = self.params["seconds"].as_i64() {
            response
                .headers_mut()
                .insert(RETRY_AFTER, HeaderValue::from(seconds));
        }
        response
    }
}
