//! The steadyinvest server: HTTP, sign-in and the files of the web application.

mod agents;
mod answers;
mod routes;
pub mod settings;

pub use routes::app;
