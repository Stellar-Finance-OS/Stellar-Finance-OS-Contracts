# Backlog

Open work, roughly in the order it should be done. Pick **one** item, comment
on its GitHub issue (or open one) before starting, and follow
[`CONTRIBUTING.md`](CONTRIBUTING.md). When an item is finished, move it to
[`ISSUES.md`](ISSUES.md).

Every contract item must ship with tests for its happy path **and** every
failure path (README §5), and `./scripts/check.sh` must pass.

## reputation-registry (README §10, milestones 10–12)

| # | Item | Notes |
|---|---|---|
| RR-1 | Scaffold `contracts/reputation-registry` | Same layout as the other contracts: `lib.rs`, `types.rs`, `storage.rs`, `events.rs`, `test.rs`, `proptests.rs` |
| RR-2 | `types.rs`: `Error` (codes 1–7), `Attestation`, badge ids, level bounds | Error codes are public API: append-only |
| RR-3 | `storage.rs`: issuer, pending issuer, attestations, per-subject badge index | Persistent entries get `ttl::extend_persistent` on every read and write |
| RR-4 | `events.rs`: `attested`, `revoked`, `issuer_changed` | Update `docs/events.md` and the `event_topic_xdr_matches_docs` test together |
| RR-5 | `__constructor(issuer)` and `issuer()` | |
| RR-6 | `attest(subject, badge, level, expires_at, evidence_hash)` | Failure paths: wrong signer, level 0 and 4, past expiry, unknown badge |
| RR-7 | `get(subject, badge)` with `expired: bool` | Expired once `now >= expires_at`, like the vault |
| RR-8 | `badges(subject)`, bounded at 16 ids (`TooManyBadges`) | |
| RR-9 | `revoke(subject, badge)` | Failure paths: wrong signer, missing badge |
| RR-10 | `propose_issuer` / `accept_issuer` two-step rotation | Failure path: accepting without a matching proposal |
| RR-11 | Property tests | `get` never returns an unexpired badge after `revoke`; level validation matches the spec |
| RR-12 | Docs: threat model, coverage report, testnet runbook | |
| RR-13 | `deploy.sh` + `deployments/*.json` include `reputationRegistry` | Constructor needs `REPUTATION_ISSUER` |
| RR-14 | `bindings.sh`, `verify-deployment.sh`, `build.sh` include the new contract | |
| RR-15 | Deploy workflow: issuer input + smoke test | |

## Operations

| # | Item | Notes |
|---|---|---|
| OPS-1 | Run the testnet deploy workflow (milestone 6) | Needs real approver addresses; fills `deployments/testnet.json` |
| OPS-2 | Merge the generated TypeScript bindings (milestone 7) | Produced by OPS-1's PR |
| OPS-3 | Backend indexer consumes `paid` events (milestone 8) | Lives in `finance-os-api` |
| OPS-4 | External audit | Required before any mainnet deployment (README §5) |
