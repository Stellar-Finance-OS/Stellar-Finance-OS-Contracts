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
    fn now(&self) -> u64 {
        self.env.ledger().timestamp()
    }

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

    /// Issuer revokes; returns whether the contract accepted it.
    fn revoke(&self, badge: &Symbol) -> bool {
        let args = (self.subject.clone(), badge.clone()).into_val(&self.env);
        mock(&self.env, &self.issuer, &self.registry_id, "revoke", args);
        matches!(self.registry.try_revoke(&self.subject, badge), Ok(Ok(())))
    }

    fn advance(&self, secs: u64) {
        self.env.ledger().with_mut(|l| l.timestamp += secs);
    }
}

/// One issuer action in a random history.
#[derive(Clone, Debug)]
enum Op {
    Attest {
        badge: usize,
        level: u32,
        valid_for: u64,
    },
    Revoke {
        badge: usize,
    },
    Advance {
        secs: u64,
    },
}

fn op() -> impl Strategy<Value = Op> {
    prop_oneof![
        (0..KNOWN_BADGES.len(), 1u32..=3, 1u64..10_000).prop_map(|(badge, level, valid_for)| {
            Op::Attest {
                badge,
                level,
                valid_for,
            }
        }),
        (0..KNOWN_BADGES.len()).prop_map(|badge| Op::Revoke { badge }),
        (0u64..20_000).prop_map(|secs| Op::Advance { secs }),
    ]
}

proptest! {
    #![proptest_config(ProptestConfig { cases: 48, ..ProptestConfig::default() })]

    /// README §10: `get` never returns an unexpired badge after `revoke`.
    /// Once a badge is revoked it stays absent, whatever time passes, until
    /// the issuer attests it again.
    #[test]
    fn get_never_returns_a_badge_after_revoke(ops in prop::collection::vec(op(), 1..24)) {
        let w = world();
        // revoked[i]: badge i was revoked and not re-attested since.
        let mut revoked = std::vec![false; KNOWN_BADGES.len()];
        for op in ops {
            match op {
                Op::Attest { badge, level, valid_for } => {
                    let expires_at = w.now() + valid_for;
                    prop_assert!(w.attest(&KNOWN_BADGES[badge], level, expires_at));
                    revoked[badge] = false;
                }
                Op::Revoke { badge } => {
                    if w.revoke(&KNOWN_BADGES[badge]) {
                        revoked[badge] = true;
                    }
                }
                Op::Advance { secs } => w.advance(secs),
            }
            for (i, badge) in KNOWN_BADGES.iter().enumerate() {
                if revoked[i] {
                    prop_assert_eq!(w.registry.get(&w.subject, badge), None);
                    prop_assert!(!w.registry.badges(&w.subject).contains(badge));
                }
            }
        }
    }
}

proptest! {
    #![proptest_config(ProptestConfig { cases: 48, ..ProptestConfig::default() })]

    /// After any history, the contract agrees with a simple model:
    /// `get` returns exactly the latest attestation per badge (expired iff
    /// `now >= expires_at`), and `badges` lists exactly the badges held,
    /// without duplicates and within `MAX_BADGES_PER_SUBJECT`.
    #[test]
    fn state_matches_model(ops in prop::collection::vec(op(), 1..24)) {
        let w = world();
        // model[i] = Some((level, expires_at)) while badge i is held.
        let mut model: std::vec::Vec<Option<(u32, u64)>> = std::vec![None; KNOWN_BADGES.len()];
        for op in ops {
            match op {
                Op::Attest { badge, level, valid_for } => {
                    let expires_at = w.now() + valid_for;
                    prop_assert!(w.attest(&KNOWN_BADGES[badge], level, expires_at));
                    model[badge] = Some((level, expires_at));
                }
                Op::Revoke { badge } => {
                    prop_assert_eq!(w.revoke(&KNOWN_BADGES[badge]), model[badge].is_some());
                    model[badge] = None;
                }
                Op::Advance { secs } => w.advance(secs),
            }
            let held = w.registry.badges(&w.subject);
            prop_assert!(held.len() <= crate::types::MAX_BADGES_PER_SUBJECT);
            for (i, badge) in KNOWN_BADGES.iter().enumerate() {
                let got = w.registry.get(&w.subject, badge);
                match model[i] {
                    None => {
                        prop_assert_eq!(got, None);
                        prop_assert!(!held.contains(badge));
                    }
                    Some((level, expires_at)) => {
                        let got = got.unwrap();
                        prop_assert_eq!(got.level, level);
                        prop_assert_eq!(got.expires_at, expires_at);
                        prop_assert_eq!(got.expired, w.now() >= expires_at);
                        prop_assert_eq!(held.iter().filter(|b| b == badge).count(), 1);
                    }
                }
            }
        }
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

    /// `attest` accepts an expiry iff it is strictly after the ledger time,
    /// and a freshly attested badge is never reported as expired.
    #[test]
    fn expiry_validation_matches_spec(now in 0u64..u64::MAX / 2, offset in -1_000i64..1_000) {
        let w = world();
        w.env.ledger().with_mut(|l| l.timestamp = now);
        let expires_at = now.saturating_add_signed(offset);
        let badge = &KNOWN_BADGES[1];
        let ok = w.attest(badge, 2, expires_at);
        prop_assert_eq!(ok, expires_at > w.now());
        if ok {
            prop_assert!(!w.registry.get(&w.subject, badge).unwrap().expired);
        }
    }

    /// Whatever arguments they pass, a signer other than the issuer can never
    /// create or remove a badge: both calls fail auth and state is unchanged.
    #[test]
    fn only_the_issuer_can_write(badge in 0..KNOWN_BADGES.len(), level in 1u32..=3, held in any::<bool>()) {
        let w = world();
        let badge = &KNOWN_BADGES[badge];
        if held {
            prop_assert!(w.attest(badge, 1, START + 100));
        }
        let before = w.registry.get(&w.subject, badge);
        let mallory = Address::generate(&w.env);
        let evidence = BytesN::from_array(&w.env, &[1; 32]);

        let args = (w.subject.clone(), badge.clone(), level, START + 50, evidence.clone()).into_val(&w.env);
        mock(&w.env, &mallory, &w.registry_id, "attest", args);
        prop_assert!(w.registry.try_attest(&w.subject, badge, &level, &(START + 50), &evidence).is_err());

        let args = (w.subject.clone(), badge.clone()).into_val(&w.env);
        mock(&w.env, &mallory, &w.registry_id, "revoke", args);
        prop_assert!(w.registry.try_revoke(&w.subject, badge).is_err());

        prop_assert_eq!(w.registry.get(&w.subject, badge), before);
    }
}
