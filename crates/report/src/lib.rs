//! steadyinvest-report — the study PDF and the single `Study → core` construction path.
//!
//! - [`form`] owns the single `Study → core::StudySnapshot` construction path, so the web pages
//!   and the PDF share ONE construction — no drift.
//! - [`study`] composes the study PDF (E03-REQ-117 to 122); [`pdf`] lays its pages out with
//!   `pdf-writer`; [`words`] names the catalogue's texts: this crate holds no sentence (AD-16).

pub mod form;
pub mod frozen;
pub mod pdf;
pub mod price_age;
pub mod study;
pub mod words;

pub use pdf::NumberStyle;
pub use study::{
    Concern, RangeMove, Reread, Setter, StudyPdf, StudyState, Typed, day, render_study_pdf,
};
pub use words::{Arg, Words};
