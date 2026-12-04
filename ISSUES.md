# Done work

Finished issues and milestones, newest first. Open work lives in
[`BACKLOG.md`](BACKLOG.md); when an item there is finished, move it here with
the PR or commit that closed it. Public-surface changes are also recorded in
[`CHANGELOG.md`](CHANGELOG.md).

## Repository standards (README §12)

| Item | Closed by |
|---|---|
| `BACKLOG.md` (open) / `ISSUES.md` (done) | `feat/readme-restructure` |
| Merge guard rejecting conflict markers (`scripts/check-conflict-markers.sh`, run by `check.sh`) | `feat/readme-restructure` |
| `CODEOWNERS` for `contracts/`, `packages/common/`, `.github/`, `scripts/deploy.sh` | `feat/readme-restructure` |
| `CODE_OF_CONDUCT.md` (Contributor Covenant 2.1) | `feat/readme-restructure` |
| `LICENSE` file (Apache-2.0) | `feat/readme-restructure` |

## reputation-registry

| Item | Closed by |
|---|---|
| RR-12: Docs: threat model, coverage report, testnet runbook | `feat/readme-restructure` |
| RR-15: Deploy workflow: issuer input + smoke test | `feat/readme-restructure` |
| RR-14: `bindings.sh`, `verify-deployment.sh`, `build.sh` include the new contract | `feat/readme-restructure` |
| RR-13: `deploy.sh` + `deployments/*.json` include `reputationRegistry` | `feat/readme-restructure` |
| RR-11: Property tests | `feat/readme-restructure` |
| RR-10: `propose_issuer` / `accept_issuer` two-step rotation | `feat/readme-restructure` |
| RR-3: `storage.rs`: issuer, pending issuer, attestations, per-subject badge index | `feat/readme-restructure` |
| RR-9: `revoke(subject, badge)` | `feat/readme-restructure` |
| RR-8: `badges(subject)`, bounded at 16 ids (`TooManyBadges`) | `feat/readme-restructure` |
| RR-5: `__constructor(issuer)` and `issuer()` | `feat/readme-restructure` |
| RR-7: `get(subject, badge)` with `expired: bool` | `feat/readme-restructure` |
| RR-6: `attest(subject, badge, level, expires_at, evidence_hash)` | `feat/readme-restructure` |
| RR-4: `events.rs`: `attested`, `revoked`, `issuer_changed` | `feat/readme-restructure` |
| RR-2: `types.rs`: `Error` (codes 1–7), `Attestation`, badge ids, level bounds | `feat/readme-restructure` |
| RR-1: Scaffold `contracts/reputation-registry` | `feat/readme-restructure` |

## invoice-registry

| Item | Closed by |
|---|---|
| Self-sufficient events: the indexer needs no follow-up `get_*` read (#6) | PR #19 |
| Repair `main` after the `close` / payee merges | PR #18, `f660576` |
| Invoice `payee`, so revenue can be paid straight into an approval vault (#4) | PR #17 |
| `close(business, id)` for partially paid invoices | PR #14, PR #15 |
| Invoice-id squatting: key invoices by `(business, id)` | PR #13 |
| `register` / `pay` / `void` / `get` + events (milestone 5) | initial implementation |

## approval-vault

| Item | Closed by |
|---|---|
| `propose` rejects a `token` that isn't a token contract (error 14 `InvalidToken`) | initial implementation |
| Policy update via threshold (milestone 4) | initial implementation |
| `propose` / `approve` / `execute` / `cancel` + events (milestone 3) | initial implementation |
| Constructor and `deposit` (milestone 2) | initial implementation |

## Workspace and tooling

| Item | Closed by |
|---|---|
| Audit prep: threat model, coverage report, property tests (milestone 9) | initial implementation |
| Reproducible builds: pinned toolchain, `verify-deployment.sh`, build provenance meta | initial implementation |
| Dependabot updates for `actions/checkout` and `actions/upload-artifact` | PR #1, PR #2 |
| Workspace, `common` crate, scripts, CI (milestone 1) | initial implementation |
