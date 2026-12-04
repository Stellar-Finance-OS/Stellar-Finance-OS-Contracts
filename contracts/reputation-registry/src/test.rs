// Tests may use plain arithmetic and unwrap; the workspace lints target
// contract code (README §5).
#![allow(clippy::arithmetic_side_effects, clippy::unwrap_used, clippy::panic)]

extern crate std;

use soroban_sdk::{Env, Symbol};

use crate::types::{self, KNOWN_BADGES};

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
