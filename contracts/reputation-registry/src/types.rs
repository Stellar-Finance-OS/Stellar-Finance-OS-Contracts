//! Data types and errors for the reputation registry. Shapes follow README §10.
//!
//! No business data goes on-chain: only the badge id, its level, timestamps
//! and a hash of the evidence the backend keeps privately.

use soroban_sdk::contracterror;

/// Error codes are part of the public interface: never renumber, only append.
#[contracterror]
#[derive(Clone, Copy, Debug, Eq, PartialEq, PartialOrd, Ord)]
#[repr(u32)]
pub enum Error {
    /// Reserved. Not returned: `attest`, `revoke` and `propose_issuer` call
    /// `require_auth()` on the *stored* issuer, so any other signer is
    /// rejected by the host as an auth failure before contract code runs.
    NotIssuer = 1,
    /// `level` is outside `MIN_LEVEL..=MAX_LEVEL`.
    InvalidLevel = 2,
    /// `expires_at` isn't in the future.
    InvalidExpiry = 3,
    /// `badge` isn't one of the known badge ids.
    UnknownBadge = 4,
    /// Nothing to revoke: the subject doesn't hold that badge.
    BadgeNotFound = 5,
    /// The subject would hold more than `MAX_BADGES_PER_SUBJECT` badge ids.
    TooManyBadges = 6,
    /// `accept_issuer` without a matching `propose_issuer`.
    NoPendingIssuer = 7,
}
