// Tests may use plain arithmetic and unwrap; the workspace lints target
// contract code (README §5).
#![allow(clippy::arithmetic_side_effects, clippy::unwrap_used, clippy::panic)]

extern crate std;

use soroban_sdk::{BytesN, Env, Symbol};

use crate::types::{self, Attestation, Record, KNOWN_BADGES};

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
