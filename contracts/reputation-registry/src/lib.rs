//! Reputation registry: issuer-signed payment reputation badges that anyone
//! can verify on-chain. Records, not tokens: a badge belongs to its subject
//! and can't be transferred.
//!
//! Spec: README §10. Work items: RR-1 … RR-15 in BACKLOG.md.
#![no_std]

pub mod types;

#[cfg(test)]
mod test;

use soroban_sdk::{contract, contractimpl};

#[contract]
pub struct ReputationRegistry;

#[contractimpl]
impl ReputationRegistry {}
