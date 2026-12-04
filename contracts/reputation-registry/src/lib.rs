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

use soroban_sdk::{contract, contractimpl, Address, Env};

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
}
