//! Reputation registry: issuer-signed payment reputation badges that anyone
//! can verify on-chain. Records, not tokens: a badge belongs to its subject
//! and can't be transferred.
//!
//! Spec: README §10. History of the work items (RR-1 … RR-15): ISSUES.md.
#![no_std]

pub mod events;
mod storage;
pub mod types;

#[cfg(test)]
mod proptests;
#[cfg(test)]
mod test;

use soroban_sdk::{contract, contractimpl, Address, BytesN, Env, Symbol, Vec};

use crate::events::{Attested, IssuerChanged, Revoked};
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

    /// Step 1 of an issuer rotation: the current issuer names its successor.
    /// Nothing changes until `new_issuer` calls `accept_issuer`, so a typo
    /// can't lock the registry. Proposing again replaces the earlier proposal.
    pub fn propose_issuer(env: Env, new_issuer: Address) {
        storage::get_issuer(&env).require_auth();
        storage::bump_instance(&env);
        storage::set_pending_issuer(&env, &new_issuer);
    }

    /// Step 2 of an issuer rotation: the proposed issuer accepts. Requires
    /// `new_issuer`'s auth, so the old issuer can't hand the registry to an
    /// address that can't sign. Fails with `NoPendingIssuer` unless
    /// `new_issuer` is exactly the pending proposal.
    pub fn accept_issuer(env: Env, new_issuer: Address) -> Result<(), Error> {
        new_issuer.require_auth();
        storage::bump_instance(&env);
        if storage::get_pending_issuer(&env) != Some(new_issuer.clone()) {
            return Err(Error::NoPendingIssuer);
        }
        let old_issuer = storage::get_issuer(&env);
        storage::set_issuer(&env, &new_issuer);
        storage::clear_pending_issuer(&env);

        IssuerChanged {
            old_issuer,
            new_issuer,
        }
        .publish(&env);
        Ok(())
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
        let mut badges = storage::get_badges(&env, &subject);
        if add_badge_id(&mut badges, &badge)? {
            storage::set_badges(&env, &subject, &badges);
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

    /// Remove `subject`'s `badge`, e.g. when its evidence is later found
    /// invalid. Only the issuer can call this. Afterwards `get` returns `None`
    /// and `badges` no longer lists it.
    pub fn revoke(env: Env, subject: Address, badge: Symbol) -> Result<(), Error> {
        storage::get_issuer(&env).require_auth();
        storage::bump_instance(&env);
        // Existence check only: no point bumping the TTL of an entry that
        // is about to be deleted.
        if !storage::has_record(&env, &subject, &badge) {
            return Err(Error::BadgeNotFound);
        }
        storage::remove_record(&env, &subject, &badge);
        let mut badges = storage::get_badges(&env, &subject);
        if let Some(i) = badges.first_index_of(&badge) {
            badges.remove(i);
        }
        storage::set_or_clear_badges(&env, &subject, &badges);

        Revoked { subject, badge }.publish(&env);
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

    /// The badge ids `subject` holds, in the order they were first attested.
    /// Bounded: at most `MAX_BADGES_PER_SUBJECT` entries. Includes expired
    /// badges; use `get` to check each one.
    pub fn badges(env: Env, subject: Address) -> Vec<Symbol> {
        storage::bump_instance(&env);
        storage::get_badges(&env, &subject)
    }
}

/// Add `badge` to a subject's badge index. Returns `true` if it was added and
/// `false` if the subject already held it (a re-attestation). Fails with
/// `TooManyBadges` rather than letting the index grow past
/// `MAX_BADGES_PER_SUBJECT`.
fn add_badge_id(badges: &mut Vec<Symbol>, badge: &Symbol) -> Result<bool, Error> {
    if badges.contains(badge) {
        return Ok(false);
    }
    if badges.len() >= types::MAX_BADGES_PER_SUBJECT {
        return Err(Error::TooManyBadges);
    }
    badges.push_back(badge.clone());
    Ok(true)
}
