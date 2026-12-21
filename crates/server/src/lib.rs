//! The steadyinvest server: HTTP, sign-in and the files of the web application.

mod agents;
mod answers;
mod mcp;
mod openapi;
mod routes;

/// The OpenAPI description of `/api/v1`, for the tests that compare it with the answers.
#[doc(hidden)]
pub fn openapi() -> serde_json::Value {
    openapi::build()
}
pub mod settings;

pub use routes::app;
