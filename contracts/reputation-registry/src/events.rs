//! Events emitted by the reputation registry. Consumed by the backend indexer
//! and by anyone building a public trust profile.
//!
//! **Changing any of these shapes is a breaking change**: update README §10
//! and bump the major version.
//!
//! Topic layout: `[<event_name>, subject]`, except `issuer_changed`, which has
//! no subject and so only `[issuer_changed]`. The event name is the struct
//! name in snake_case.

use soroban_sdk::{contractevent, Address, BytesN, Symbol};

/// A badge was created or replaced for `subject`.
#[contractevent]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Attested {
    #[topic]
    pub subject: Address,
    pub badge: Symbol,
    pub level: u32,
    pub issued_at: u64,
    pub expires_at: u64,
    pub evidence_hash: BytesN<32>,
}

/// `subject` no longer holds `badge`.
#[contractevent]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Revoked {
    #[topic]
    pub subject: Address,
    pub badge: Symbol,
}

/// The issuer rotation finished. This event has no subject, so its only topic
/// is the event name; both issuers are in the data.
#[contractevent]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct IssuerChanged {
    pub old_issuer: Address,
    pub new_issuer: Address,
}
