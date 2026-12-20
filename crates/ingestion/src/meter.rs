//! The count of the calls that the provider bills, asked before each request leaves
//! (E04-REQ-10 to 15). The caller keeps the count; this crate only says what a request costs and
//! when the provider speaks of its limit.

use crate::error::ProviderError;
use std::future::Future;
use std::pin::Pin;

/// What EODHD counts for a `/fundamentals` request.
pub const FUNDAMENTALS_CALLS: u32 = 10;
/// What EODHD counts for any other request.
pub const OTHER_CALLS: u32 = 1;

pub type Answer<'a, T> = Pin<Box<dyn Future<Output = T> + Send + 'a>>;

/// Asked inside the turn of each request, so that no other request is under way.
pub trait CallMeter: Send + Sync {
    /// Count a request of this many calls, which then leaves; or say why it does not. `then`: the
    /// calls of the requests that complete the same work, which must fit too. They are not counted
    /// yet: each one asks in its own turn.
    fn admit(&self, calls: u32, then: u32) -> Answer<'_, Result<(), ProviderError>>;
    /// The provider says that the limit of the account is reached.
    fn limit_reached(&self) -> Answer<'_, ()>;
    /// The pause that these requests ask after the end of any request, longer than that of the
    /// line: a run's (E04-REQ-100). None: the pause of the line.
    fn pause(&self) -> Option<std::time::Duration> {
        None
    }
}
