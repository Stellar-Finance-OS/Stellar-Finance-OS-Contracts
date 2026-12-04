//! Storage keys and accessors for the reputation registry.
//!
//! Layout:
//! * `Issuer` → **instance** storage: the only address allowed to write.
//! * `PendingIssuer` → **instance** storage: set by `propose_issuer`, cleared
//!   by `accept_issuer`.
//! * `Attestation(subject, badge)` → **persistent** storage, one [`Record`]
//!   per badge a subject holds.
//! * `Badges(subject)` → **persistent** storage: the badge ids the subject
//!   holds, at most `MAX_BADGES_PER_SUBJECT`. Absent when it holds none.
//!
//! TTL strategy (see `finance_os_common::ttl`): every entrypoint bumps the
//! instance TTL. Every attestation read/write bumps that entry's TTL, so a
//! badge someone is still checking stays live. Badges nobody reads may be
//! archived after about 30 days; they remain restorable, and an archived
//! badge is never reported as current.

use finance_os_common::ttl;
use soroban_sdk::{contracttype, Address, Env, Symbol, Vec};

use crate::types::Record;

#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum DataKey {
    Issuer,
    PendingIssuer,
    Attestation(Address, Symbol),
    Badges(Address),
}

pub fn bump_instance(env: &Env) {
    ttl::extend_instance(env);
}

pub fn get_issuer(env: &Env) -> Address {
    env.storage()
        .instance()
        .get(&DataKey::Issuer)
        .expect("issuer is set by the constructor")
}

pub fn set_issuer(env: &Env, issuer: &Address) {
    env.storage().instance().set(&DataKey::Issuer, issuer);
}

pub fn set_pending_issuer(env: &Env, new_issuer: &Address) {
    env.storage()
        .instance()
        .set(&DataKey::PendingIssuer, new_issuer);
}

pub fn get_pending_issuer(env: &Env) -> Option<Address> {
    env.storage().instance().get(&DataKey::PendingIssuer)
}

pub fn clear_pending_issuer(env: &Env) {
    env.storage().instance().remove(&DataKey::PendingIssuer);
}

pub fn get_record(env: &Env, subject: &Address, badge: &Symbol) -> Option<Record> {
    let key = DataKey::Attestation(subject.clone(), badge.clone());
    let record = env.storage().persistent().get(&key);
    if record.is_some() {
        ttl::extend_persistent(env, &key);
    }
    record
}

pub fn has_record(env: &Env, subject: &Address, badge: &Symbol) -> bool {
    env.storage()
        .persistent()
        .has(&DataKey::Attestation(subject.clone(), badge.clone()))
}

pub fn set_record(env: &Env, subject: &Address, badge: &Symbol, record: &Record) {
    let key = DataKey::Attestation(subject.clone(), badge.clone());
    env.storage().persistent().set(&key, record);
    ttl::extend_persistent(env, &key);
}

pub fn remove_record(env: &Env, subject: &Address, badge: &Symbol) {
    env.storage()
        .persistent()
        .remove(&DataKey::Attestation(subject.clone(), badge.clone()));
}

pub fn get_badges(env: &Env, subject: &Address) -> Vec<Symbol> {
    let key = DataKey::Badges(subject.clone());
    match env.storage().persistent().get(&key) {
        Some(badges) => {
            ttl::extend_persistent(env, &key);
            badges
        }
        None => Vec::new(env),
    }
}

pub fn set_badges(env: &Env, subject: &Address, badges: &Vec<Symbol>) {
    let key = DataKey::Badges(subject.clone());
    env.storage().persistent().set(&key, badges);
    ttl::extend_persistent(env, &key);
}

/// Store the index, or delete it once the subject holds no badges.
pub fn set_or_clear_badges(env: &Env, subject: &Address, badges: &Vec<Symbol>) {
    if badges.is_empty() {
        env.storage()
            .persistent()
            .remove(&DataKey::Badges(subject.clone()));
    } else {
        set_badges(env, subject, badges);
    }
}
