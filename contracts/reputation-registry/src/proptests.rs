//! Property tests: invariants that must hold for any sequence of issuer
//! actions (README §10 security requirements).
#![allow(clippy::arithmetic_side_effects, clippy::unwrap_used, clippy::panic)]

extern crate std;

use proptest::prelude::*;
use soroban_sdk::{
    testutils::{Address as _, Ledger as _, MockAuth, MockAuthInvoke},
    Address, BytesN, Env, IntoVal, Symbol, Val,
};

use crate::{types::KNOWN_BADGES, ReputationRegistry, ReputationRegistryClient};

const START: u64 = 1_000_000;

fn mock(env: &Env, signer: &Address, contract: &Address, f: &str, args: soroban_sdk::Vec<Val>) {
    env.mock_auths(&[MockAuth {
        address: signer,
        invoke: &MockAuthInvoke {
            contract,
            fn_name: f,
            args,
            sub_invokes: &[],
        },
    }]);
}

struct World<'a> {
    env: Env,
    registry_id: Address,
    registry: ReputationRegistryClient<'a>,
    issuer: Address,
    subject: Address,
}

/// A registry with one issuer and one subject, at ledger time `START`.
fn world<'a>() -> World<'a> {
    let env = Env::default();
    env.ledger().with_mut(|l| l.timestamp = START);
    let issuer = Address::generate(&env);
    let registry_id = env.register(ReputationRegistry, (issuer.clone(),));
    let registry = ReputationRegistryClient::new(&env, &registry_id);
    let subject = Address::generate(&env);
    World {
        env,
        registry_id,
        registry,
        issuer,
        subject,
    }
}

impl World<'_> {
    /// Issuer attests; returns whether the contract accepted it.
    fn attest(&self, badge: &Symbol, level: u32, expires_at: u64) -> bool {
        let evidence = BytesN::from_array(&self.env, &[9; 32]);
        let args = (
            self.subject.clone(),
            badge.clone(),
            level,
            expires_at,
            evidence.clone(),
        )
            .into_val(&self.env);
        mock(&self.env, &self.issuer, &self.registry_id, "attest", args);
        matches!(
            self.registry
                .try_attest(&self.subject, badge, &level, &expires_at, &evidence),
            Ok(Ok(()))
        )
    }
}

proptest! {
    #![proptest_config(ProptestConfig { cases: 64, ..ProptestConfig::default() })]

    /// `attest` accepts a level iff it is within 1..=3.
    #[test]
    fn level_validation_matches_spec(level in any::<u32>()) {
        let w = world();
        let ok = w.attest(&KNOWN_BADGES[0], level, START + 1);
        prop_assert_eq!(ok, (1..=3).contains(&level));
    }
}
