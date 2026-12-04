//! Data types and errors for the reputation registry. Shapes follow README §10.
//!
//! No business data goes on-chain: only the badge id, its level, timestamps
//! and a hash of the evidence the backend keeps privately.

use soroban_sdk::{contracterror, contracttype, symbol_short, BytesN, Symbol};

/// Pays invoices from other businesses on time.
pub const BADGE_ON_TIME: Symbol = symbol_short!("on_time");
/// Verified payee: paid by many distinct payers.
pub const BADGE_PAYEE: Symbol = symbol_short!("payee");
/// Clean Books: consecutive months reconciled.
pub const BADGE_BOOKS: Symbol = symbol_short!("books");
/// Volume tier (a tier only, never an amount).
pub const BADGE_VOLUME: Symbol = symbol_short!("volume");

/// Every badge id `attest` accepts (README §10).
pub const KNOWN_BADGES: [Symbol; 4] = [BADGE_ON_TIME, BADGE_PAYEE, BADGE_BOOKS, BADGE_VOLUME];

/// `true` if `badge` is one of [`KNOWN_BADGES`].
pub fn is_known_badge(badge: &Symbol) -> bool {
    KNOWN_BADGES.iter().any(|known| known == badge)
}

/// Lowest badge level.
pub const MIN_LEVEL: u32 = 1;
/// Highest badge level.
pub const MAX_LEVEL: u32 = 3;

/// `true` if `level` is within `MIN_LEVEL..=MAX_LEVEL`.
pub const fn is_valid_level(level: u32) -> bool {
    level >= MIN_LEVEL && level <= MAX_LEVEL
}

/// Most badge ids one subject may hold. Keeps `badges(subject)` and the
/// per-subject index bounded.
pub const MAX_BADGES_PER_SUBJECT: u32 = 16;

/// What is stored per `(subject, badge)`. `expired` is not stored: it
/// depends on the ledger time of the read, so `get` computes it.
#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Record {
    pub level: u32,
    /// Ledger timestamp of the `attest` call that wrote this record.
    pub issued_at: u64,
    /// The badge is expired once the ledger timestamp is `>= expires_at`.
    pub expires_at: u64,
    /// SHA-256 of the evidence the backend keeps privately.
    pub evidence_hash: BytesN<32>,
}

/// What `get(subject, badge)` returns (README §10).
#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Attestation {
    pub badge: Symbol,
    pub level: u32,
    pub issued_at: u64,
    pub expires_at: u64,
    pub evidence_hash: BytesN<32>,
    /// `true` once the ledger timestamp is `>= expires_at`. Computed at read
    /// time, so stale reputation never looks current.
    pub expired: bool,
}

impl Attestation {
    /// Build the public view of `record` as seen at ledger time `now`.
    pub fn from_record(badge: Symbol, record: Record, now: u64) -> Self {
        Attestation {
            badge,
            level: record.level,
            issued_at: record.issued_at,
            expires_at: record.expires_at,
            evidence_hash: record.evidence_hash,
            expired: now >= record.expires_at,
        }
    }
}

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
