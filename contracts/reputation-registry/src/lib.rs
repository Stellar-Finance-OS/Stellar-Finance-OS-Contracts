//! Reputation registry: issuer-signed payment reputation badges that anyone
//! can verify on-chain. Records, not tokens: a badge belongs to its subject
//! and can't be transferred.
//!
//! Spec: README §10. Work items: RR-1 … RR-15 in BACKLOG.md.
#![no_std]

pub mod events;
mod storage;
pub mod types;

#[cfg(test)]
mod test;

use soroban_sdk::{contract, contractimpl, Address, BytesN, Env, Symbol};

use crate::events::Attested;
use crate::types::{Attestation, Error, Record};

#[contract]
pub struct ReputationRegistry;

#[contractimpl]
impl ReputationRegistry {
    /// Set the issuer: the only address that can `attest`, `revoke` or start
    /// an issuer rotation. There is no admin; the deployer has no rights.
    /// The issuer should itself be a multisig account, not a single key.
    pub fn __constructor(env: Env, issuer: Address) {
        storage::set_issuer(&env, &issuer);
        storage::bump_instance(&env);
    }

    /// The current issuer.
    pub fn issuer(env: Env) -> Address {
        storage::bump_instance(&env);
        storage::get_issuer(&env)
    }

    /// Create or replace `subject`'s `badge`. Only the issuer can call this.
    ///
    /// `badge` must be a known badge id, `level` within 1–3 and `expires_at`
    /// strictly in the future. `evidence_hash` is a SHA-256 of evidence the
    /// backend keeps privately: no business data goes on-chain.
    pub fn attest(
        env: Env,
        subject: Address,
        badge: Symbol,
        level: u32,
        expires_at: u64,
        evidence_hash: BytesN<32>,
    ) -> Result<(), Error> {
        storage::get_issuer(&env).require_auth();
        storage::bump_instance(&env);
        if !types::is_known_badge(&badge) {
            return Err(Error::UnknownBadge);
        }
        if !types::is_valid_level(level) {
            return Err(Error::InvalidLevel);
        }
        let now = env.ledger().timestamp();
        if expires_at <= now {
            return Err(Error::InvalidExpiry);
        }

        storage::set_record(
            &env,
            &subject,
            &badge,
            &Record {
                level,
                issued_at: now,
                expires_at,
                evidence_hash: evidence_hash.clone(),
            },
        );
        Attested {
            subject,
            badge,
            level,
            issued_at: now,
            expires_at,
            evidence_hash,
        }
        .publish(&env);
        Ok(())
    }

    /// `subject`'s `badge`, or `None` if it doesn't hold it. An expired badge
    /// is still returned, with `expired: true`, so callers can tell "never
    /// held" from "lapsed".
    pub fn get(env: Env, subject: Address, badge: Symbol) -> Option<Attestation> {
        storage::bump_instance(&env);
        let now = env.ledger().timestamp();
        storage::get_record(&env, &subject, &badge)
            .map(|record| Attestation::from_record(badge, record, now))
    }
}
