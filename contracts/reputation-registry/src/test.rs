// Tests may use plain arithmetic and unwrap; the workspace lints target
// contract code (README §5).
#![allow(clippy::arithmetic_side_effects, clippy::unwrap_used, clippy::panic)]

extern crate std;

use soroban_sdk::{
    testutils::{
        storage::{Instance as _, Persistent as _},
        Address as _, Ledger as _, MockAuth, MockAuthInvoke,
    },
    Address, BytesN, Env, IntoVal, Symbol, Val,
};

use crate::{
    types::{self, Attestation, Error, Record, KNOWN_BADGES},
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
        env.ledger().with_mut(|l| l.timestamp = START);
        Setup {
            env,
            registry_id,
            registry,
            issuer,
        }
    }
}

/// Ledger time every fixture starts at.
const START: u64 = 1_000_000;
/// A comfortable validity window for attestations in tests.
const YEAR: u64 = 365 * 24 * 60 * 60;

impl Setup<'_> {
    fn hash(&self, n: u8) -> BytesN<32> {
        BytesN::from_array(&self.env, &[n; 32])
    }

    fn now(&self) -> u64 {
        self.env.ledger().timestamp()
    }

    fn set_time(&self, t: u64) {
        self.env.ledger().with_mut(|l| l.timestamp = t);
    }

    fn try_attest(
        &self,
        signer: &Address,
        subject: &Address,
        badge: &Symbol,
        level: u32,
        expires_at: u64,
    ) -> Result<(), Option<Error>> {
        let evidence = self.hash(0xE0);
        let args = (
            subject.clone(),
            badge.clone(),
            level,
            expires_at,
            evidence.clone(),
        )
            .into_val(&self.env);
        auth(&self.env, signer, &self.registry_id, "attest", args);
        match self
            .registry
            .try_attest(subject, badge, &level, &expires_at, &evidence)
        {
            Ok(Ok(())) => Ok(()),
            Err(Ok(e)) => Err(Some(e)),
            _ => Err(None),
        }
    }

    fn try_revoke(
        &self,
        signer: &Address,
        subject: &Address,
        badge: &Symbol,
    ) -> Result<(), Option<Error>> {
        let args = (subject.clone(), badge.clone()).into_val(&self.env);
        auth(&self.env, signer, &self.registry_id, "revoke", args);
        match self.registry.try_revoke(subject, badge) {
            Ok(Ok(())) => Ok(()),
            Err(Ok(e)) => Err(Some(e)),
            _ => Err(None),
        }
    }

    fn try_propose_issuer(&self, signer: &Address, new_issuer: &Address) -> Result<(), Option<()>> {
        let args = (new_issuer.clone(),).into_val(&self.env);
        auth(&self.env, signer, &self.registry_id, "propose_issuer", args);
        // `propose_issuer` has no contract errors: it can only fail auth.
        match self.registry.try_propose_issuer(new_issuer) {
            Ok(Ok(())) => Ok(()),
            _ => Err(None),
        }
    }

    fn try_accept_issuer(
        &self,
        signer: &Address,
        new_issuer: &Address,
    ) -> Result<(), Option<Error>> {
        let args = (new_issuer.clone(),).into_val(&self.env);
        auth(&self.env, signer, &self.registry_id, "accept_issuer", args);
        match self.registry.try_accept_issuer(new_issuer) {
            Ok(Ok(())) => Ok(()),
            Err(Ok(e)) => Err(Some(e)),
            _ => Err(None),
        }
    }

    /// Issuer attests `badge` at `level` for `subject`, valid for a year.
    fn attest(&self, subject: &Address, badge: &Symbol, level: u32) {
        self.try_attest(&self.issuer, subject, badge, level, self.now() + YEAR)
            .expect("attest ok");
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

// ---------------------------------------------------------------- attest

#[test]
fn attest_creates_badge() {
    let s = Setup::new();
    let subject = Address::generate(&s.env);
    s.attest(&subject, &types::BADGE_ON_TIME, 2);
    let a = s.registry.get(&subject, &types::BADGE_ON_TIME).unwrap();
    assert_eq!(a.badge, types::BADGE_ON_TIME);
    assert_eq!(a.level, 2);
    assert_eq!(a.issued_at, START);
    assert_eq!(a.expires_at, START + YEAR);
    assert_eq!(a.evidence_hash, s.hash(0xE0));
    assert!(!a.expired);
}

#[test]
fn attest_emits_attested_event() {
    use soroban_sdk::{testutils::Events as _, Event as _};
    let s = Setup::new();
    let subject = Address::generate(&s.env);
    s.attest(&subject, &types::BADGE_PAYEE, 3);
    let expected = crate::events::Attested {
        subject: subject.clone(),
        badge: types::BADGE_PAYEE,
        level: 3,
        issued_at: START,
        expires_at: START + YEAR,
        evidence_hash: s.hash(0xE0),
    };
    assert_eq!(
        s.env
            .events()
            .all()
            .filter_by_contract(&s.registry_id)
            .events(),
        [expected.to_xdr(&s.env, &s.registry_id)]
    );
}

#[test]
fn attest_rejects_wrong_signer() {
    let s = Setup::new();
    let subject = Address::generate(&s.env);
    let mallory = Address::generate(&s.env);
    let res = s.try_attest(&mallory, &subject, &types::BADGE_ON_TIME, 1, START + YEAR);
    assert_eq!(res, Err(None), "host auth failure, not a contract error");
    assert_eq!(s.registry.get(&subject, &types::BADGE_ON_TIME), None);
}

#[test]
fn attest_rejects_subject_self_attesting() {
    let s = Setup::new();
    let subject = Address::generate(&s.env);
    let res = s.try_attest(&subject, &subject, &types::BADGE_ON_TIME, 3, START + YEAR);
    assert_eq!(res, Err(None));
    assert_eq!(s.registry.get(&subject, &types::BADGE_ON_TIME), None);
}

#[test]
fn attest_rejects_level_zero() {
    let s = Setup::new();
    let subject = Address::generate(&s.env);
    let res = s.try_attest(&s.issuer, &subject, &types::BADGE_ON_TIME, 0, START + YEAR);
    assert_eq!(res, Err(Some(Error::InvalidLevel)));
    assert_eq!(s.registry.get(&subject, &types::BADGE_ON_TIME), None);
}

#[test]
fn attest_rejects_level_four() {
    let s = Setup::new();
    let subject = Address::generate(&s.env);
    let res = s.try_attest(&s.issuer, &subject, &types::BADGE_ON_TIME, 4, START + YEAR);
    assert_eq!(res, Err(Some(Error::InvalidLevel)));
    assert_eq!(s.registry.get(&subject, &types::BADGE_ON_TIME), None);
}

#[test]
fn attest_accepts_levels_one_to_three() {
    let s = Setup::new();
    for (level, badge) in [
        (1, types::BADGE_ON_TIME),
        (2, types::BADGE_PAYEE),
        (3, types::BADGE_BOOKS),
    ] {
        let subject = Address::generate(&s.env);
        s.attest(&subject, &badge, level);
        assert_eq!(s.registry.get(&subject, &badge).unwrap().level, level);
    }
}

#[test]
fn attest_rejects_past_expiry() {
    let s = Setup::new();
    let subject = Address::generate(&s.env);
    let res = s.try_attest(&s.issuer, &subject, &types::BADGE_ON_TIME, 1, START - 1);
    assert_eq!(res, Err(Some(Error::InvalidExpiry)));
    let res = s.try_attest(&s.issuer, &subject, &types::BADGE_ON_TIME, 1, 0);
    assert_eq!(res, Err(Some(Error::InvalidExpiry)));
}

#[test]
fn attest_rejects_expiry_equal_to_now() {
    let s = Setup::new();
    let subject = Address::generate(&s.env);
    let res = s.try_attest(&s.issuer, &subject, &types::BADGE_ON_TIME, 1, START);
    assert_eq!(res, Err(Some(Error::InvalidExpiry)));
}

#[test]
fn attest_accepts_expiry_one_second_ahead() {
    let s = Setup::new();
    let subject = Address::generate(&s.env);
    s.try_attest(&s.issuer, &subject, &types::BADGE_ON_TIME, 1, START + 1)
        .unwrap();
    assert!(
        !s.registry
            .get(&subject, &types::BADGE_ON_TIME)
            .unwrap()
            .expired
    );
}

#[test]
fn attest_rejects_unknown_badge() {
    let s = Setup::new();
    let subject = Address::generate(&s.env);
    let fake = Symbol::new(&s.env, "vip");
    let res = s.try_attest(&s.issuer, &subject, &fake, 1, START + YEAR);
    assert_eq!(res, Err(Some(Error::UnknownBadge)));
    assert_eq!(s.registry.get(&subject, &fake), None);
}

#[test]
fn attest_accepts_every_known_badge() {
    let s = Setup::new();
    let subject = Address::generate(&s.env);
    for badge in KNOWN_BADGES {
        s.attest(&subject, &badge, 1);
        assert!(s.registry.get(&subject, &badge).is_some());
    }
}

#[test]
fn attest_replaces_existing_badge() {
    let s = Setup::new();
    let subject = Address::generate(&s.env);
    s.attest(&subject, &types::BADGE_VOLUME, 1);
    s.set_time(START + 100);
    s.attest(&subject, &types::BADGE_VOLUME, 3);
    let a = s.registry.get(&subject, &types::BADGE_VOLUME).unwrap();
    assert_eq!(a.level, 3);
    assert_eq!(a.issued_at, START + 100);
    assert_eq!(a.expires_at, START + 100 + YEAR);
}

// ---------------------------------------------------------------- get

#[test]
fn get_unknown_returns_none() {
    let s = Setup::new();
    let subject = Address::generate(&s.env);
    assert_eq!(s.registry.get(&subject, &types::BADGE_ON_TIME), None);
    assert_eq!(s.registry.get(&subject, &Symbol::new(&s.env, "vip")), None);
}

#[test]
fn get_reports_expired_after_expires_at() {
    let s = Setup::new();
    let subject = Address::generate(&s.env);
    s.attest(&subject, &types::BADGE_ON_TIME, 2);
    s.set_time(START + YEAR - 1);
    assert!(
        !s.registry
            .get(&subject, &types::BADGE_ON_TIME)
            .unwrap()
            .expired
    );
    s.set_time(START + YEAR);
    let a = s.registry.get(&subject, &types::BADGE_ON_TIME).unwrap();
    assert!(a.expired, "expired once now >= expires_at");
    assert_eq!(a.level, 2, "the record itself is unchanged");
}

#[test]
fn reattesting_an_expired_badge_renews_it() {
    let s = Setup::new();
    let subject = Address::generate(&s.env);
    s.attest(&subject, &types::BADGE_BOOKS, 1);
    s.set_time(START + 2 * YEAR);
    assert!(
        s.registry
            .get(&subject, &types::BADGE_BOOKS)
            .unwrap()
            .expired
    );
    s.attest(&subject, &types::BADGE_BOOKS, 1);
    assert!(
        !s.registry
            .get(&subject, &types::BADGE_BOOKS)
            .unwrap()
            .expired
    );
}

#[test]
fn subjects_are_independent() {
    let s = Setup::new();
    let a = Address::generate(&s.env);
    let b = Address::generate(&s.env);
    s.attest(&a, &types::BADGE_ON_TIME, 3);
    assert_eq!(s.registry.get(&b, &types::BADGE_ON_TIME), None);
    s.attest(&b, &types::BADGE_ON_TIME, 1);
    assert_eq!(s.registry.get(&a, &types::BADGE_ON_TIME).unwrap().level, 3);
    assert_eq!(s.registry.get(&b, &types::BADGE_ON_TIME).unwrap().level, 1);
}

#[test]
fn badge_ids_are_independent() {
    let s = Setup::new();
    let subject = Address::generate(&s.env);
    s.attest(&subject, &types::BADGE_ON_TIME, 3);
    s.attest(&subject, &types::BADGE_VOLUME, 1);
    assert_eq!(
        s.registry
            .get(&subject, &types::BADGE_ON_TIME)
            .unwrap()
            .level,
        3
    );
    assert_eq!(
        s.registry
            .get(&subject, &types::BADGE_VOLUME)
            .unwrap()
            .level,
        1
    );
    assert_eq!(s.registry.get(&subject, &types::BADGE_PAYEE), None);
}

#[test]
fn get_requires_no_auth() {
    let s = Setup::new();
    let subject = Address::generate(&s.env);
    s.attest(&subject, &types::BADGE_ON_TIME, 1);
    s.registry.get(&subject, &types::BADGE_ON_TIME);
    assert!(s.env.auths().is_empty());
}

// ---------------------------------------------------------------- badges

#[test]
fn badges_empty_for_new_subject() {
    let s = Setup::new();
    let subject = Address::generate(&s.env);
    assert!(s.registry.badges(&subject).is_empty());
}

#[test]
fn badges_lists_ids_in_attestation_order() {
    let s = Setup::new();
    let subject = Address::generate(&s.env);
    s.attest(&subject, &types::BADGE_VOLUME, 1);
    s.attest(&subject, &types::BADGE_ON_TIME, 2);
    assert_eq!(
        s.registry.badges(&subject),
        soroban_sdk::vec![&s.env, types::BADGE_VOLUME, types::BADGE_ON_TIME]
    );
}

#[test]
fn reattesting_does_not_duplicate_badge_id() {
    let s = Setup::new();
    let subject = Address::generate(&s.env);
    s.attest(&subject, &types::BADGE_BOOKS, 1);
    s.attest(&subject, &types::BADGE_BOOKS, 2);
    s.attest(&subject, &types::BADGE_BOOKS, 3);
    assert_eq!(
        s.registry.badges(&subject),
        soroban_sdk::vec![&s.env, types::BADGE_BOOKS]
    );
}

#[test]
fn rejected_attest_does_not_touch_badge_index() {
    let s = Setup::new();
    let subject = Address::generate(&s.env);
    let _ = s.try_attest(&s.issuer, &subject, &types::BADGE_ON_TIME, 0, START + YEAR);
    let _ = s.try_attest(&s.issuer, &subject, &types::BADGE_ON_TIME, 1, START);
    let _ = s.try_attest(
        &s.issuer,
        &subject,
        &Symbol::new(&s.env, "vip"),
        1,
        START + YEAR,
    );
    assert!(s.registry.badges(&subject).is_empty());
}

/// Only four badge ids exist today, so `attest` can't reach the cap; this
/// exercises the guard directly so it holds if more ids are added later.
#[test]
fn badge_index_rejects_more_than_max_ids() {
    let env = Env::default();
    let mut badges = soroban_sdk::Vec::new(&env);
    for i in 0..types::MAX_BADGES_PER_SUBJECT {
        let id = Symbol::new(&env, &std::format!("b{i}"));
        assert_eq!(crate::add_badge_id(&mut badges, &id), Ok(true));
    }
    assert_eq!(badges.len(), types::MAX_BADGES_PER_SUBJECT);
    let extra = Symbol::new(&env, "extra");
    assert_eq!(
        crate::add_badge_id(&mut badges, &extra),
        Err(Error::TooManyBadges)
    );
    // An id already held is still fine at the cap (re-attestation).
    let held = Symbol::new(&env, "b0");
    assert_eq!(crate::add_badge_id(&mut badges, &held), Ok(false));
    assert_eq!(badges.len(), types::MAX_BADGES_PER_SUBJECT);
}

// ---------------------------------------------------------------- revoke

#[test]
fn revoke_removes_badge() {
    let s = Setup::new();
    let subject = Address::generate(&s.env);
    s.attest(&subject, &types::BADGE_ON_TIME, 2);
    s.try_revoke(&s.issuer, &subject, &types::BADGE_ON_TIME)
        .unwrap();
    assert_eq!(s.registry.get(&subject, &types::BADGE_ON_TIME), None);
    assert!(s.registry.badges(&subject).is_empty());
}

#[test]
fn revoke_emits_revoked_event() {
    use soroban_sdk::{testutils::Events as _, Event as _};
    let s = Setup::new();
    let subject = Address::generate(&s.env);
    s.attest(&subject, &types::BADGE_PAYEE, 1);
    s.try_revoke(&s.issuer, &subject, &types::BADGE_PAYEE)
        .unwrap();
    let expected = crate::events::Revoked {
        subject: subject.clone(),
        badge: types::BADGE_PAYEE,
    };
    assert_eq!(
        s.env
            .events()
            .all()
            .filter_by_contract(&s.registry_id)
            .events(),
        [expected.to_xdr(&s.env, &s.registry_id)]
    );
}

#[test]
fn revoke_rejects_wrong_signer() {
    let s = Setup::new();
    let subject = Address::generate(&s.env);
    s.attest(&subject, &types::BADGE_ON_TIME, 1);
    let mallory = Address::generate(&s.env);
    assert_eq!(
        s.try_revoke(&mallory, &subject, &types::BADGE_ON_TIME),
        Err(None)
    );
    assert!(s.registry.get(&subject, &types::BADGE_ON_TIME).is_some());
}

#[test]
fn revoke_rejects_subject_as_signer() {
    let s = Setup::new();
    let subject = Address::generate(&s.env);
    s.attest(&subject, &types::BADGE_ON_TIME, 1);
    assert_eq!(
        s.try_revoke(&subject, &subject, &types::BADGE_ON_TIME),
        Err(None)
    );
    assert!(s.registry.get(&subject, &types::BADGE_ON_TIME).is_some());
}

#[test]
fn revoke_rejects_missing_badge() {
    let s = Setup::new();
    let subject = Address::generate(&s.env);
    assert_eq!(
        s.try_revoke(&s.issuer, &subject, &types::BADGE_ON_TIME),
        Err(Some(Error::BadgeNotFound))
    );
}

#[test]
fn revoke_twice_fails() {
    let s = Setup::new();
    let subject = Address::generate(&s.env);
    s.attest(&subject, &types::BADGE_ON_TIME, 1);
    s.try_revoke(&s.issuer, &subject, &types::BADGE_ON_TIME)
        .unwrap();
    assert_eq!(
        s.try_revoke(&s.issuer, &subject, &types::BADGE_ON_TIME),
        Err(Some(Error::BadgeNotFound))
    );
}

#[test]
fn revoke_unknown_badge_id_is_not_found() {
    let s = Setup::new();
    let subject = Address::generate(&s.env);
    assert_eq!(
        s.try_revoke(&s.issuer, &subject, &Symbol::new(&s.env, "vip")),
        Err(Some(Error::BadgeNotFound))
    );
}

#[test]
fn revoke_keeps_other_badges() {
    let s = Setup::new();
    let subject = Address::generate(&s.env);
    s.attest(&subject, &types::BADGE_ON_TIME, 1);
    s.attest(&subject, &types::BADGE_PAYEE, 2);
    s.attest(&subject, &types::BADGE_BOOKS, 3);
    s.try_revoke(&s.issuer, &subject, &types::BADGE_PAYEE)
        .unwrap();
    assert_eq!(
        s.registry.badges(&subject),
        soroban_sdk::vec![&s.env, types::BADGE_ON_TIME, types::BADGE_BOOKS]
    );
    assert_eq!(
        s.registry.get(&subject, &types::BADGE_BOOKS).unwrap().level,
        3
    );
}

#[test]
fn revoke_leaves_other_subjects_alone() {
    let s = Setup::new();
    let a = Address::generate(&s.env);
    let b = Address::generate(&s.env);
    s.attest(&a, &types::BADGE_ON_TIME, 1);
    s.attest(&b, &types::BADGE_ON_TIME, 1);
    s.try_revoke(&s.issuer, &a, &types::BADGE_ON_TIME).unwrap();
    assert!(s.registry.get(&b, &types::BADGE_ON_TIME).is_some());
    assert_eq!(s.registry.badges(&b).len(), 1);
}

#[test]
fn revoke_works_on_expired_badge() {
    let s = Setup::new();
    let subject = Address::generate(&s.env);
    s.attest(&subject, &types::BADGE_ON_TIME, 1);
    s.set_time(START + 2 * YEAR);
    s.try_revoke(&s.issuer, &subject, &types::BADGE_ON_TIME)
        .unwrap();
    assert_eq!(s.registry.get(&subject, &types::BADGE_ON_TIME), None);
}

#[test]
fn revoked_badge_can_be_reattested() {
    let s = Setup::new();
    let subject = Address::generate(&s.env);
    s.attest(&subject, &types::BADGE_ON_TIME, 1);
    s.try_revoke(&s.issuer, &subject, &types::BADGE_ON_TIME)
        .unwrap();
    s.attest(&subject, &types::BADGE_ON_TIME, 2);
    assert_eq!(
        s.registry
            .get(&subject, &types::BADGE_ON_TIME)
            .unwrap()
            .level,
        2
    );
    assert_eq!(s.registry.badges(&subject).len(), 1);
}

// ---------------------------------------------------------------- issuer rotation

#[test]
fn rotation_replaces_issuer() {
    let s = Setup::new();
    let next = Address::generate(&s.env);
    s.try_propose_issuer(&s.issuer, &next).unwrap();
    assert_eq!(
        s.registry.issuer(),
        s.issuer,
        "nothing changes until accepted"
    );
    s.try_accept_issuer(&next, &next).unwrap();
    assert_eq!(s.registry.issuer(), next);
}

#[test]
fn accept_issuer_emits_issuer_changed() {
    use soroban_sdk::{testutils::Events as _, Event as _};
    let s = Setup::new();
    let next = Address::generate(&s.env);
    s.try_propose_issuer(&s.issuer, &next).unwrap();
    s.try_accept_issuer(&next, &next).unwrap();
    let expected = crate::events::IssuerChanged {
        old_issuer: s.issuer.clone(),
        new_issuer: next.clone(),
    };
    assert_eq!(
        s.env
            .events()
            .all()
            .filter_by_contract(&s.registry_id)
            .events(),
        [expected.to_xdr(&s.env, &s.registry_id)]
    );
}

#[test]
fn propose_issuer_emits_no_event() {
    use soroban_sdk::testutils::Events as _;
    let s = Setup::new();
    let next = Address::generate(&s.env);
    s.try_propose_issuer(&s.issuer, &next).unwrap();
    assert!(s
        .env
        .events()
        .all()
        .filter_by_contract(&s.registry_id)
        .events()
        .is_empty());
}

#[test]
fn propose_issuer_rejects_wrong_signer() {
    let s = Setup::new();
    let mallory = Address::generate(&s.env);
    assert_eq!(s.try_propose_issuer(&mallory, &mallory), Err(None));
    assert_eq!(
        s.try_accept_issuer(&mallory, &mallory),
        Err(Some(Error::NoPendingIssuer))
    );
    assert_eq!(s.registry.issuer(), s.issuer);
}

#[test]
fn accept_issuer_without_proposal_fails() {
    let s = Setup::new();
    let next = Address::generate(&s.env);
    assert_eq!(
        s.try_accept_issuer(&next, &next),
        Err(Some(Error::NoPendingIssuer))
    );
    assert_eq!(s.registry.issuer(), s.issuer);
}

#[test]
fn accept_issuer_rejects_a_different_address() {
    let s = Setup::new();
    let next = Address::generate(&s.env);
    let other = Address::generate(&s.env);
    s.try_propose_issuer(&s.issuer, &next).unwrap();
    assert_eq!(
        s.try_accept_issuer(&other, &other),
        Err(Some(Error::NoPendingIssuer))
    );
    assert_eq!(s.registry.issuer(), s.issuer);
}

#[test]
fn accept_issuer_rejects_wrong_signer() {
    let s = Setup::new();
    let next = Address::generate(&s.env);
    s.try_propose_issuer(&s.issuer, &next).unwrap();
    // The old issuer can't accept on the new issuer's behalf.
    assert_eq!(s.try_accept_issuer(&s.issuer, &next), Err(None));
    assert_eq!(s.registry.issuer(), s.issuer);
}

#[test]
fn second_proposal_replaces_first() {
    let s = Setup::new();
    let typo = Address::generate(&s.env);
    let intended = Address::generate(&s.env);
    s.try_propose_issuer(&s.issuer, &typo).unwrap();
    s.try_propose_issuer(&s.issuer, &intended).unwrap();
    assert_eq!(
        s.try_accept_issuer(&typo, &typo),
        Err(Some(Error::NoPendingIssuer))
    );
    s.try_accept_issuer(&intended, &intended).unwrap();
    assert_eq!(s.registry.issuer(), intended);
}

#[test]
fn accept_issuer_twice_fails() {
    let s = Setup::new();
    let next = Address::generate(&s.env);
    s.try_propose_issuer(&s.issuer, &next).unwrap();
    s.try_accept_issuer(&next, &next).unwrap();
    assert_eq!(
        s.try_accept_issuer(&next, &next),
        Err(Some(Error::NoPendingIssuer))
    );
}

#[test]
fn old_issuer_loses_rights_after_rotation() {
    let s = Setup::new();
    let subject = Address::generate(&s.env);
    let next = Address::generate(&s.env);
    s.attest(&subject, &types::BADGE_ON_TIME, 1);
    s.try_propose_issuer(&s.issuer, &next).unwrap();
    s.try_accept_issuer(&next, &next).unwrap();

    let res = s.try_attest(&s.issuer, &subject, &types::BADGE_PAYEE, 1, START + YEAR);
    assert_eq!(res, Err(None), "old issuer can no longer attest");
    assert_eq!(
        s.try_revoke(&s.issuer, &subject, &types::BADGE_ON_TIME),
        Err(None),
        "old issuer can no longer revoke"
    );
    s.try_attest(&next, &subject, &types::BADGE_PAYEE, 2, START + YEAR)
        .unwrap();
    s.try_revoke(&next, &subject, &types::BADGE_ON_TIME)
        .unwrap();
}

#[test]
fn existing_badges_survive_rotation() {
    let s = Setup::new();
    let subject = Address::generate(&s.env);
    let next = Address::generate(&s.env);
    s.attest(&subject, &types::BADGE_BOOKS, 3);
    s.try_propose_issuer(&s.issuer, &next).unwrap();
    s.try_accept_issuer(&next, &next).unwrap();
    assert_eq!(
        s.registry.get(&subject, &types::BADGE_BOOKS).unwrap().level,
        3
    );
}

#[test]
fn pending_proposal_does_not_block_the_current_issuer() {
    let s = Setup::new();
    let subject = Address::generate(&s.env);
    let next = Address::generate(&s.env);
    s.try_propose_issuer(&s.issuer, &next).unwrap();
    // While a rotation is pending, the current issuer keeps full rights.
    s.attest(&subject, &types::BADGE_ON_TIME, 1);
    s.try_revoke(&s.issuer, &subject, &types::BADGE_ON_TIME)
        .unwrap();
}

// ---------------------------------------------------------------- recorded auth trees

/// The recorded authorisation for a direct call to `contract.fn_name(args)`.
fn contract_call(
    env: &Env,
    contract: &Address,
    fn_name: &str,
    args: soroban_sdk::Vec<Val>,
) -> soroban_sdk::testutils::AuthorizedInvocation {
    soroban_sdk::testutils::AuthorizedInvocation {
        function: soroban_sdk::testutils::AuthorizedFunction::Contract((
            contract.clone(),
            Symbol::new(env, fn_name),
            args,
        )),
        sub_invocations: std::vec![],
    }
}

#[test]
fn attest_requires_exactly_the_issuer_auth() {
    let s = Setup::new();
    let subject = Address::generate(&s.env);
    s.attest(&subject, &types::BADGE_ON_TIME, 1);
    let args = (
        subject.clone(),
        types::BADGE_ON_TIME,
        1u32,
        START + YEAR,
        s.hash(0xE0),
    )
        .into_val(&s.env);
    assert_eq!(
        s.env.auths(),
        std::vec![(
            s.issuer.clone(),
            contract_call(&s.env, &s.registry_id, "attest", args)
        )]
    );
}

#[test]
fn revoke_requires_exactly_the_issuer_auth() {
    let s = Setup::new();
    let subject = Address::generate(&s.env);
    s.attest(&subject, &types::BADGE_ON_TIME, 1);
    s.try_revoke(&s.issuer, &subject, &types::BADGE_ON_TIME)
        .unwrap();
    let args = (subject.clone(), types::BADGE_ON_TIME).into_val(&s.env);
    assert_eq!(
        s.env.auths(),
        std::vec![(
            s.issuer.clone(),
            contract_call(&s.env, &s.registry_id, "revoke", args)
        )]
    );
}

#[test]
fn propose_issuer_requires_exactly_the_issuer_auth() {
    let s = Setup::new();
    let next = Address::generate(&s.env);
    s.try_propose_issuer(&s.issuer, &next).unwrap();
    let args = (next.clone(),).into_val(&s.env);
    assert_eq!(
        s.env.auths(),
        std::vec![(
            s.issuer.clone(),
            contract_call(&s.env, &s.registry_id, "propose_issuer", args)
        )]
    );
}

#[test]
fn accept_issuer_requires_exactly_the_new_issuer_auth() {
    let s = Setup::new();
    let next = Address::generate(&s.env);
    s.try_propose_issuer(&s.issuer, &next).unwrap();
    s.try_accept_issuer(&next, &next).unwrap();
    let args = (next.clone(),).into_val(&s.env);
    assert_eq!(
        s.env.auths(),
        std::vec![(
            next.clone(),
            contract_call(&s.env, &s.registry_id, "accept_issuer", args)
        )]
    );
}

#[test]
fn views_require_no_auth() {
    let s = Setup::new();
    let subject = Address::generate(&s.env);
    s.registry.issuer();
    assert!(s.env.auths().is_empty());
    s.registry.badges(&subject);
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

fn record_ttl(s: &Setup, subject: &Address, badge: &Symbol) -> u32 {
    s.env.as_contract(&s.registry_id, || {
        s.env
            .storage()
            .persistent()
            .get_ttl(&crate::storage::DataKey::Attestation(
                subject.clone(),
                badge.clone(),
            ))
    })
}

#[test]
fn attestation_ttl_is_extended_on_write() {
    let s = Setup::new();
    let subject = Address::generate(&s.env);
    s.attest(&subject, &types::BADGE_ON_TIME, 1);
    assert!(
        record_ttl(&s, &subject, &types::BADGE_ON_TIME)
            >= finance_os_common::ttl::PERSISTENT_LIFETIME_THRESHOLD
    );
}

#[test]
fn attestation_ttl_is_extended_on_read() {
    let s = Setup::new();
    let subject = Address::generate(&s.env);
    s.attest(&subject, &types::BADGE_ON_TIME, 1);
    let start = record_ttl(&s, &subject, &types::BADGE_ON_TIME);
    let step = 2 * finance_os_common::ttl::DAY_IN_LEDGERS;
    s.env.ledger().with_mut(|l| l.sequence_number += step);
    assert!(
        record_ttl(&s, &subject, &types::BADGE_ON_TIME)
            < finance_os_common::ttl::PERSISTENT_LIFETIME_THRESHOLD
    );
    s.registry.get(&subject, &types::BADGE_ON_TIME);
    assert_eq!(record_ttl(&s, &subject, &types::BADGE_ON_TIME), start);
}

fn index_ttl(s: &Setup, subject: &Address) -> u32 {
    s.env.as_contract(&s.registry_id, || {
        s.env
            .storage()
            .persistent()
            .get_ttl(&crate::storage::DataKey::Badges(subject.clone()))
    })
}

#[test]
fn badge_index_ttl_is_extended_on_write_and_read() {
    let s = Setup::new();
    let subject = Address::generate(&s.env);
    s.attest(&subject, &types::BADGE_ON_TIME, 1);
    let start = index_ttl(&s, &subject);
    assert!(start >= finance_os_common::ttl::PERSISTENT_LIFETIME_THRESHOLD);
    let step = 2 * finance_os_common::ttl::DAY_IN_LEDGERS;
    s.env.ledger().with_mut(|l| l.sequence_number += step);
    assert!(index_ttl(&s, &subject) < finance_os_common::ttl::PERSISTENT_LIFETIME_THRESHOLD);
    s.registry.badges(&subject);
    assert_eq!(index_ttl(&s, &subject), start);
}

#[test]
fn revoking_last_badge_deletes_index_entry() {
    let s = Setup::new();
    let subject = Address::generate(&s.env);
    s.attest(&subject, &types::BADGE_ON_TIME, 1);
    s.try_revoke(&s.issuer, &subject, &types::BADGE_ON_TIME)
        .unwrap();
    let has_index = s.env.as_contract(&s.registry_id, || {
        s.env
            .storage()
            .persistent()
            .has(&crate::storage::DataKey::Badges(subject.clone()))
    });
    assert!(!has_index, "no empty index left behind");
}

#[test]
fn every_entrypoint_extends_instance_ttl() {
    let s = Setup::new();
    let subject = Address::generate(&s.env);
    let next = Address::generate(&s.env);
    let step = 2 * finance_os_common::ttl::DAY_IN_LEDGERS;
    let threshold = finance_os_common::ttl::INSTANCE_LIFETIME_THRESHOLD;
    let age = |s: &Setup| {
        s.env.ledger().with_mut(|l| l.sequence_number += step);
        assert!(instance_ttl(s) < threshold);
    };

    age(&s);
    s.attest(&subject, &types::BADGE_ON_TIME, 1);
    assert!(instance_ttl(&s) >= threshold, "attest");
    age(&s);
    s.registry.get(&subject, &types::BADGE_ON_TIME);
    assert!(instance_ttl(&s) >= threshold, "get");
    age(&s);
    s.registry.badges(&subject);
    assert!(instance_ttl(&s) >= threshold, "badges");
    age(&s);
    s.try_revoke(&s.issuer, &subject, &types::BADGE_ON_TIME)
        .unwrap();
    assert!(instance_ttl(&s) >= threshold, "revoke");
    age(&s);
    s.try_propose_issuer(&s.issuer, &next).unwrap();
    assert!(instance_ttl(&s) >= threshold, "propose_issuer");
    age(&s);
    s.try_accept_issuer(&next, &next).unwrap();
    assert!(instance_ttl(&s) >= threshold, "accept_issuer");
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
