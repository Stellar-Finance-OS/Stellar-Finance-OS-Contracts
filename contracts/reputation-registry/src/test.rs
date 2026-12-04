// Tests may use plain arithmetic and unwrap; the workspace lints target
// contract code (README §5).
#![allow(clippy::arithmetic_side_effects, clippy::unwrap_used, clippy::panic)]

extern crate std;

use soroban_sdk::{
    testutils::{storage::Instance as _, Address as _, Ledger as _, MockAuth, MockAuthInvoke},
    Address, BytesN, Env, Symbol, Val,
};

use crate::{
    types::{self, Attestation, Record, KNOWN_BADGES},
    ReputationRegistry, ReputationRegistryClient,
};

/// Test fixture: a registry whose issuer is `issuer`.
///
/// Auth is mocked explicitly per call (AGENTS.md rule 2), never with
/// `mock_all_auths`.
#[allow(dead_code)]
struct Setup<'a> {
    env: Env,
    registry_id: Address,
    registry: ReputationRegistryClient<'a>,
    issuer: Address,
}

impl Setup<'_> {
    fn new() -> Self {
        let env = Env::default();
        let issuer = Address::generate(&env);
        let registry_id = env.register(ReputationRegistry, (issuer.clone(),));
        let registry = ReputationRegistryClient::new(&env, &registry_id);
        Setup {
            env,
            registry_id,
            registry,
            issuer,
        }
    }
}

/// Mock exactly one authorisation: `signer` authorises `contract.fn_name(args)`.
#[allow(dead_code)]
fn auth(
    env: &Env,
    signer: &Address,
    contract: &Address,
    fn_name: &str,
    args: soroban_sdk::Vec<Val>,
) {
    env.mock_auths(&[MockAuth {
        address: signer,
        invoke: &MockAuthInvoke {
            contract,
            fn_name,
            args,
            sub_invokes: &[],
        },
    }]);
}

// ---------------------------------------------------------------- constructor

#[test]
fn constructor_sets_issuer() {
    let s = Setup::new();
    assert_eq!(s.registry.issuer(), s.issuer);
}

#[test]
fn constructor_requires_no_auth() {
    let s = Setup::new();
    assert!(s.env.auths().is_empty());
}

// ---------------------------------------------------------------- storage TTL

fn instance_ttl(s: &Setup) -> u32 {
    s.env
        .as_contract(&s.registry_id, || s.env.storage().instance().get_ttl())
}

#[test]
fn issuer_view_extends_instance_ttl() {
    let s = Setup::new();
    let step = 2 * finance_os_common::ttl::DAY_IN_LEDGERS;
    s.env.ledger().with_mut(|l| l.sequence_number += step);
    assert!(instance_ttl(&s) < finance_os_common::ttl::INSTANCE_LIFETIME_THRESHOLD);
    s.registry.issuer();
    assert!(instance_ttl(&s) >= finance_os_common::ttl::INSTANCE_LIFETIME_THRESHOLD);
}

// ---------------------------------------------------------------- types

#[test]
fn known_badges_match_readme() {
    let env = Env::default();
    for id in ["on_time", "payee", "books", "volume"] {
        assert!(types::is_known_badge(&Symbol::new(&env, id)), "{id}");
    }
    assert_eq!(KNOWN_BADGES.len(), 4);
}

#[test]
fn unknown_badges_are_rejected() {
    let env = Env::default();
    for id in ["", "on_tim", "ontime", "ON_TIME", "transfer", "volume2"] {
        assert!(!types::is_known_badge(&Symbol::new(&env, id)), "{id}");
    }
}

#[test]
fn levels_one_to_three_are_valid() {
    assert!(!types::is_valid_level(0));
    assert!(types::is_valid_level(1));
    assert!(types::is_valid_level(2));
    assert!(types::is_valid_level(3));
    assert!(!types::is_valid_level(4));
    assert!(!types::is_valid_level(u32::MAX));
}

#[test]
fn attestation_expires_at_expires_at_not_after() {
    let env = Env::default();
    let record = Record {
        level: 2,
        issued_at: 100,
        expires_at: 200,
        evidence_hash: BytesN::from_array(&env, &[7; 32]),
    };
    let badge = types::BADGE_BOOKS;
    let view = |now| Attestation::from_record(badge.clone(), record.clone(), now);
    assert!(!view(100).expired);
    assert!(!view(199).expired);
    assert!(view(200).expired, "expired once now >= expires_at");
    assert!(view(u64::MAX).expired);
    let v = view(150);
    assert_eq!(v.badge, types::BADGE_BOOKS);
    assert_eq!(v.level, 2);
    assert_eq!(v.issued_at, 100);
    assert_eq!(v.expires_at, 200);
    assert_eq!(v.evidence_hash, record.evidence_hash);
}

// ---------------------------------------------------------------- docs/events.md

#[test]
fn event_topic_xdr_matches_docs() {
    use crate::events;
    use soroban_sdk::{
        xdr::{ContractEventBody, Limits, ScVal, WriteXdr},
        Event as _,
    };
    let env = Env::default();
    let contract = Address::generate(&env);
    let a = Address::generate(&env);
    let b = Address::generate(&env);
    let hash = BytesN::from_array(&env, &[1; 32]);
    // (event, topic 0 as base64 XDR, has a subject topic)
    let cases: std::vec::Vec<(soroban_sdk::xdr::ContractEvent, &str, bool)> = std::vec![
        (
            events::Attested {
                subject: a.clone(),
                badge: types::BADGE_ON_TIME,
                level: 1,
                issued_at: 1,
                expires_at: 2,
                evidence_hash: hash.clone(),
            }
            .to_xdr(&env, &contract),
            "AAAADwAAAAhhdHRlc3RlZA==",
            true,
        ),
        (
            events::Revoked {
                subject: a.clone(),
                badge: types::BADGE_ON_TIME,
            }
            .to_xdr(&env, &contract),
            "AAAADwAAAAdyZXZva2VkAA==",
            true,
        ),
        (
            events::IssuerChanged {
                old_issuer: a.clone(),
                new_issuer: b.clone(),
            }
            .to_xdr(&env, &contract),
            "AAAADwAAAA5pc3N1ZXJfY2hhbmdlZAAA",
            false,
        ),
    ];
    for (ev, expected, has_subject) in cases {
        let ContractEventBody::V0(body) = ev.body;
        assert_eq!(
            body.topics[0].to_xdr_base64(Limits::none()).unwrap(),
            expected
        );
        if has_subject {
            assert_eq!(body.topics.len(), 2);
            assert!(matches!(body.topics[1], ScVal::Address(_)));
        } else {
            assert_eq!(body.topics.len(), 1);
        }
        let ScVal::Map(Some(map)) = body.data else {
            panic!("data is not a map")
        };
        let keys: std::vec::Vec<_> = map.iter().map(|e| e.key.clone()).collect();
        let mut sorted = keys.clone();
        sorted.sort();
        assert_eq!(keys, sorted);
    }
}
