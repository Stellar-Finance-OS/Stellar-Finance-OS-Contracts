//! Storage keys and accessors for the reputation registry.
//!
//! Layout:
//! * `Issuer` → **instance** storage: the only address allowed to write.
//!
//! TTL strategy (see `finance_os_common::ttl`): every entrypoint bumps the
//! instance TTL.

use finance_os_common::ttl;
use soroban_sdk::{contracttype, Address, Env};

#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum DataKey {
    Issuer,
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
