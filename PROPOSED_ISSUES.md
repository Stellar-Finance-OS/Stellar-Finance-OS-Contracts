# Proposed issues

Ten high-impact issues for the next phase of Stellar Finance OS — Contracts.
Each one is written to be copied straight into a GitHub issue: it explains the
problem with references to the current code, proposes a solution, lists the
tasks, and gives acceptance criteria a reviewer can check.

They were chosen by reading the contracts, tests, scripts, CI and the known
limitations in [README §5](README.md#5-security) and the
[threat model](docs/threat-model.md). Pick **one**, comment on its GitHub issue
before starting, and follow [`CONTRIBUTING.md`](CONTRIBUTING.md). When an issue
is done, record it in [`ISSUES.md`](ISSUES.md).

Every issue that touches contract code must also meet the standing rules:
tests for the happy path **and** every failure path, explicit auth mocking (no
`mock_all_auths()`), TTL extended on every read and write, errors appended
(never renumbered), `docs/events.md` + `event_topic_xdr_matches_docs` updated
together, and `./scripts/check.sh` passing. A change to a function signature,
event shape or error code is a **major version bump** and needs a
`CHANGELOG.md` entry.

## Index

| # | Issue | Area | Priority | Size | Breaking? |
|---|---|---|---|---|---|
| 1 | [Execution timelock for vault payouts and policy changes](#1-execution-timelock-for-vault-payouts-and-policy-changes) | approval-vault, security | 🔴 High | L | Yes |
| 2 | [Constructor-fixed token allow-list](#2-constructor-fixed-token-allow-list) | invoice-registry, approval-vault, security | 🔴 High | M | Yes |
| 3 | [On-chain due dates so "paid on time" is verifiable](#3-on-chain-due-dates-so-paid-on-time-is-verifiable) | invoice-registry, reputation | 🟠 Medium | M | Yes |
| 4 | [Resource-cost regression tests for worst-case calls](#4-resource-cost-regression-tests-for-worst-case-calls) | all contracts, CI | 🔴 High | M | No |
| 5 | [Upgrade to soroban-sdk 30 and retire the audit ignores](#5-upgrade-to-soroban-sdk-30-and-retire-the-audit-ignores) | workspace, supply chain | 🟠 Medium | M | Possibly |
| 6 | [Batch `attest` / `revoke` in reputation-registry](#6-batch-attest--revoke-in-reputation-registry) | reputation-registry | 🟠 Medium | M | No (additive) |
| 7 | [Versioned TypeScript bindings package with a CI drift check](#7-versioned-typescript-bindings-package-with-a-ci-drift-check) | bindings, CI, integration | 🟠 Medium | M | No |
| 8 | [Stateful model-based property tests for the vault and invoices](#8-stateful-model-based-property-tests-for-the-vault-and-invoices) | approval-vault, invoice-registry, testing | 🔴 High | M | No |
| 9 | [TTL archival: restore tooling, docs and tests](#9-ttl-archival-restore-tooling-docs-and-tests) | all contracts, ops | 🟠 Medium | S–M | No |
| 10 | [Approver-gated upgrade path (ADR first)](#10-approver-gated-upgrade-path-adr-first) | approval-vault, architecture | 🟡 Planned | L | Yes |

Sizes: **S** ≈ a day, **M** ≈ a few days, **L** ≈ a week or more, including tests and docs.

Suggested order: 4 and 8 first (they make every later change safer), then 1
and 2 (the two biggest security gaps), then 3, 6, 7, 9, 5, and 10 last (it
depends on 1).

---

## 1. Execution timelock for vault payouts and policy changes

**Labels:** `approval-vault` `security` `breaking-change` · **Priority:** 🔴 High · **Size:** L

### Problem

Once a payment proposal reaches `threshold` approvals, **anyone can call
`execute` in the same ledger** (`contracts/approval-vault/src/lib.rs`,
`execute`). The same is true of `update_policy`. If `threshold` approver keys
are compromised (for example 2 of a 2-of-3 vault), an attacker can propose,
approve and drain the treasury, or replace the approver set, in one go. The
honest approvers never get a chance to `cancel`.

M-of-N stops a *single* compromised key. A timelock is the standard second
layer: it gives the rest of the organisation, and the backend's monitoring, a
window to notice and react.

### Proposed solution

- Add `execution_delay: u64` (seconds) to `Policy`, validated as
  `0 ≤ execution_delay ≤ MAX_EXECUTION_DELAY` (e.g. 14 days, well inside the
  30-day TTL window). `0` keeps today's behaviour.
- Add `ready_at: Option<u64>` to `Proposal` and `PolicyProposal`. When an
  `approve` / `approve_policy_update` first brings the count of *current*
  approvals to `threshold`, set `ready_at = now + execution_delay`.
- `execute` / `update_policy` fail with a new error `TimelockActive` while
  `now < ready_at`.
- Approvals are re-filtered against the current policy (existing
  `count_valid_approvals` rule). If the count drops below `threshold`, clear
  `ready_at` so the delay restarts once the threshold is met again.
- `propose` / `propose_policy_update` reject `expires_at < now + delay` with
  `InvalidExpiry`, so a proposal can't expire before it could ever run.
- Changes to `execution_delay` itself go through `propose_policy_update` and
  are subject to the **current** delay. An attacker can't shorten it and
  drain in one step.
- `approved` events gain `ready_at`, so the indexer can show a countdown and
  alert on payouts that are ready.

### Tasks

- [ ] `types.rs`: `Policy.execution_delay`, `Proposal.ready_at`, `PolicyProposal.ready_at`, `MAX_EXECUTION_DELAY`; append errors `TimelockActive` (15) and `InvalidDelay` (16)
- [ ] Constructor and `validate_policy`: validate the delay
- [ ] `approve` / `approve_policy_update`: set or clear `ready_at`
- [ ] `execute` / `update_policy`: enforce `ready_at`
- [ ] `propose` / `propose_policy_update`: expiry must cover the delay
- [ ] `events.rs`: `approved` gains `ready_at`; `policy_proposed` / `policy_updated` gain `execution_delay`
- [ ] Tests: execute before / at / after `ready_at`; delay `0` behaves like today; `ready_at` reset when a removed approver drops the count; expiry shorter than the delay rejected; shortening the delay is itself delayed; delay above the max rejected
- [ ] Property test: no payout ever happens earlier than `ready_at`
- [ ] Update README §3, `docs/events.md`, `docs/threat-model.md` (new V-row), `deploy.sh` (`VAULT_EXECUTION_DELAY`), deploy workflow input, `CHANGELOG.md` (major bump)

### Acceptance criteria

- With `execution_delay = D > 0`, `execute` returns `TimelockActive` for every `now < ready_at` and succeeds at `now == ready_at` (given threshold, balance and expiry hold).
- Any approver can still `cancel` during the delay, and a cancelled proposal can never execute.
- `execution_delay = 0` passes the existing vault test suite unchanged, apart from new event fields.
- A policy proposal that lowers `execution_delay` can't be applied before the *old* delay has passed.
- `./scripts/check.sh` passes, and coverage of `approval-vault/src/lib.rs` stays at 100% lines.

---

## 2. Constructor-fixed token allow-list

**Labels:** `invoice-registry` `approval-vault` `security` `breaking-change` · **Priority:** 🔴 High · **Size:** M

### Problem

Both token-handling contracts accept **any** token contract. The only check is
`require_token`, which calls `decimals()` (`invoice-registry/src/lib.rs` and
`approval-vault/src/lib.rs`). A malicious contract that answers `decimals()`
passes. That contract can then make our registry emit a perfectly shaped `paid`
event, from *our* contract id, for a "payment" in a worthless token. The same
goes for `deposited` in the vault.

Today the whole defence is "the indexer must allow-list tokens" (README §5
limitation 1, threat model R8 / V15). That's a rule every consumer must
remember, and the public can't check it by looking at the chain.

### Proposed solution

- **invoice-registry:** add `__constructor(allowed_tokens: Vec<Address>)`,
  bounded (e.g. ≤ 10 tokens, no duplicates), stored in instance storage and
  **immutable** (the registry has no admin, by design). An empty list keeps
  today's "any token" behaviour for test deployments. `register` fails with a
  new error `TokenNotAllowed` (12) when the list is non-empty and `token` isn't
  in it.
- **approval-vault:** add `allowed_tokens` to `Policy`, so the list is changed
  through the existing M-of-N policy flow. `deposit`, `propose` and
  `execute` fail with `TokenNotAllowed` (17, or the next free code) for other
  tokens. `execute` re-checks, so removing a token from the list also blocks
  payouts already proposed in it.
- New views: `allowed_tokens()` on both contracts.
- `deploy.sh` and the deploy workflow take the allow-list, e.g. the testnet
  USDC SAC id from `stellar contract id asset --asset USDC:<issuer>`.

### Tasks

- [ ] Registry constructor, storage key, view, and the check in `register`
- [ ] Vault `Policy.allowed_tokens`, validation (bound, no duplicates), checks in `deposit` / `propose` / `execute`
- [ ] Append the error codes; update README §3 / §4 error tables
- [ ] Tests: allowed token works; disallowed token rejected in `register`, `deposit`, `propose`; empty list allows any token; duplicate or oversized list rejected at construction / policy proposal; policy update can add and remove tokens; a proposal for a token later removed from the list can't `execute`
- [ ] Constructor-error tests use `#[should_panic(expected = "Error(Contract, #N)")]`
- [ ] Update `deploy.sh` (`REGISTRY_ALLOWED_TOKENS`, `VAULT_ALLOWED_TOKENS`), `deploy-testnet.yml`, `docs/testnet-runbook.md`
- [ ] Update `docs/threat-model.md` (R8, V10, V15 become mitigated on-chain), README §5 limitation 1, `CHANGELOG.md`

### Acceptance criteria

- With a non-empty allow-list, no `registered`, `paid` or `deposited` event can ever name a token outside it. A property test generates random token addresses to prove this.
- `allowed_tokens()` returns exactly the configured list. On the registry it can't be changed after deployment.
- The vault's list can only change through `propose_policy_update` → `update_policy` with threshold approvals.
- The existing tests pass with an empty allow-list, or are updated to configure the test SAC.

---

## 3. On-chain due dates so "paid on time" is verifiable

**Labels:** `invoice-registry` `reputation` `breaking-change` · **Priority:** 🟠 Medium · **Size:** M

### Problem

The headline reputation badge is `on_time` ("pays invoices from other
businesses on time", README §10). But an `Invoice`
(`invoice-registry/src/types.rs`) has **no due date**, and the `paid` event
doesn't say *when* the invoice was settled relative to any deadline. So
"on time" can only be judged from off-chain data held by the backend. The
contract records the outcome without recording the facts it depends on, which
undercuts the point of putting reputation on-chain.

### Proposed solution

- `register(business, id, token, amount, content_hash, payee, due_at: u64)`.
  `due_at` must be in the future at registration (`InvalidDueDate`, next free
  code). `0` means "no due date", for invoices without terms.
- `Invoice` gains `due_at: u64` and `settled_at: Option<u64>`. `settled_at` is
  set to the ledger timestamp in the `pay` call that makes the invoice
  `Paid`.
- The `paid` event gains `late: bool`, true when the payment that settles the
  invoice lands after `due_at` (always false while still partially paid, and
  when `due_at == 0`). `registered` gains `due_at`.
- Document how the badge engine uses these fields. The `on_time` badge's
  `evidence_hash` should commit to the set of `(business, id)` invoices it was
  computed from, so anyone can recompute the result from chain data.

### Tasks

- [ ] `types.rs`: `Invoice.due_at`, `Invoice.settled_at`; append the `InvalidDueDate` error
- [ ] `register`: validate and store `due_at`; `pay`: set `settled_at`, compute `late`
- [ ] `events.rs`: `registered.due_at`, `paid.late`; update `docs/events.md`, the XDR doc test, and the mirroring rules
- [ ] Tests: on-time settlement; late settlement; partial payments before and after `due_at` (only the settling payment decides `late`); `due_at == 0`; past `due_at` rejected; `close` / `void` leave `settled_at` unset
- [ ] Property test: `late == (settled_at > due_at && due_at != 0)` for every settled invoice
- [ ] Update README §4, the §1 diagram, `docs/testnet-runbook.md` §5, `CHANGELOG.md` (major bump)
- [ ] Short section in README §10 on how `on_time` evidence maps to registry data

### Acceptance criteria

- For every Paid invoice with a due date, a third party can tell from chain data alone (the `registered` and final `paid` event, or `get`) whether it was paid on time.
- `late` is computed in the same call that sets `status = Paid`, from the ledger timestamp, not from caller input.
- Invoices with `due_at == 0` behave exactly as today, apart from the new fields.
- `./scripts/check.sh` passes, and `invoice-registry/src/lib.rs` stays at 100% line coverage.

---

## 4. Resource-cost regression tests for worst-case calls

**Labels:** `testing` `ci` `security` `all-contracts` · **Priority:** 🔴 High · **Size:** M

### Problem

Every Soroban transaction has hard network limits on CPU instructions, memory,
and ledger entries read and written. A call that exceeds them **always fails**.
For a vault, that means a proposal that can never execute, and funds that can't
move. Nothing in the repo measures these costs today (no use of
`env.cost_estimate()` anywhere), and several code paths grow with their inputs:

- `approval-vault`: `count_valid_approvals` and `current_approvals` loop over
  the approvals and call `policy.approvers.contains` for each one: up to
  20 × 20 comparisons in `approve`, `execute` and `update_policy`, with
  `MAX_APPROVERS = 20`.
- `approval-vault`: `propose_policy_update` validates up to 20 approvers for
  duplicates.
- `reputation-registry`: `attest` / `revoke` read and rewrite the per-subject
  badge index (up to `MAX_BADGES_PER_SUBJECT = 16` ids).
- `invoice-registry`: `pay` makes a cross-contract `transfer`.

Without measurements, a future change (more approvers, a bigger badge set,
issue 1's timelock fields) could quietly push a worst case over the limit.

### Proposed solution

Add `costs.rs` test modules that run each worst case against the **built
Wasm** (via `contractimport!` / registering the Wasm bytes, because soroban-sdk
notes that native-registered contracts miss VM costs). Read
`env.cost_estimate().resources()` (`instructions`, `mem_bytes`, read/write
entry counts) and assert each one stays below a budget set at, say, **50% of
the current network limits**. Record the measured numbers in a new
`docs/costs.md`.

### Tasks

- [ ] Decide how tests get the Wasm: a `build.rs`-free approach is to run `./scripts/build.sh` in CI before a `cargo test --features wasm-costs` job
- [ ] `approval-vault` worst cases: 20 approvers, threshold 20; `approve` that prunes many stale approvals after a policy change; `execute`; `update_policy` to a new 20-approver set
- [ ] `invoice-registry`: `register`, partial `pay`, final `pay` into an `approval-vault` payee
- [ ] `reputation-registry`: `attest` and `revoke` with a full index; `badges` with a full index
- [ ] A shared helper with the network limits as named constants, each with a link to where it comes from
- [ ] `docs/costs.md`: a table of measured instructions, memory and entries per call, plus how to regenerate it
- [ ] CI: a `costs` job in `.github/workflows/ci.yml` that builds the Wasm and runs the cost tests
- [ ] Mention the cost budget in `AGENTS.md` conventions and the PR template

### Acceptance criteria

- Each listed worst case has a test that fails if any metered resource exceeds its budget.
- The tests use the optimized Wasm built by `stellar contract build`, not the native test registration.
- `docs/costs.md` lists the current figures, and CI fails on a regression past the budget.
- If any current worst case is already above 50% of a limit, the issue documents it and either lowers the bound (e.g. `MAX_APPROVERS`) or explains the margin.

---

## 5. Upgrade to soroban-sdk 30 and retire the audit ignores

**Labels:** `dependencies` `supply-chain` `ci` · **Priority:** 🟠 Medium · **Size:** M

### Problem

The workspace is pinned to `soroban-sdk = "29.0.1"` (README §9: "30.x was RC"
at the time). That pin now carries known supply-chain debt, all of it in the
native test host:

- `.cargo/audit.toml` ignores **RUSTSEC-2026-0387** (`crypto-bigint 0.5.5`) and
  **RUSTSEC-2026-0620** (`curve25519-dalek 4.1.3` via `ed25519-dalek 2.x`).
  Neither can be fixed without a newer `soroban-env-host`.
- `cargo audit` reports nine *unsound* warnings for `heapless 0.8.0` (fixed in
  ≥ 0.9.4), plus unmaintained `chrono` and `paste`.
- `Cargo.lock` pins `curve25519-dalek 5.1.0` by hand, because
  `soroban-env-host`'s `>=4.1.3` requirement otherwise collapses onto the
  vulnerable 4.1.3. A plain `cargo update` could silently undo that.

None of this reaches the contract Wasm today, but every ignore is a standing
exception that reviewers and auditors must re-justify. An external audit
(README §5) should happen on a current SDK.

### Proposed solution

Move to the current stable soroban-sdk 30.x and the matching Stellar CLI. Fix
any API changes, then remove every audit ignore that the upgrade resolves.

### Tasks

- [ ] Bump `soroban-sdk` in `Cargo.toml`; update the Stellar CLI pin in `ci.yml`, `deploy-testnet.yml`, `release.yml` and the version check in `scripts/build.sh`
- [ ] Fix compile errors and API changes in the contracts and tests (events, `contractevent`, testutils, `cost_estimate`)
- [ ] Re-run `event_topic_xdr_matches_docs` in all three contracts; event XDR must be unchanged, or the change is documented as breaking
- [ ] Check whether contract storage layout and error codes are unchanged
- [ ] `cargo audit`: remove ignores that no longer apply. For any that remain, update the reason and revisit trigger
- [ ] Remove the manual `curve25519-dalek` lockfile pin if the new host no longer needs it
- [ ] Rebuild the Wasm; compare sizes with the current 17.4 KB / 9.8 KB / 8.4 KB and note them in the PR
- [ ] Regenerate `docs/coverage.md`; update README §9 pinned versions, `docs/verifying-builds.md` and `CHANGELOG.md`

### Acceptance criteria

- `./scripts/check.sh`, `./scripts/build.sh` and `cargo audit` all pass in CI.
- `.cargo/audit.toml` has no ignore that the upgrade made unnecessary, and each one that remains has a current justification.
- All event topic XDR values in `docs/events.md` are unchanged, or the PR is marked breaking with a migration note.
- Wasm size stays under the 64 KiB CI limit, and coverage of each `lib.rs` stays at 100% lines.

---

## 6. Batch `attest` / `revoke` in reputation-registry

**Labels:** `reputation-registry` `enhancement` · **Priority:** 🟠 Medium · **Size:** M

### Problem

Every badge expires (README §10, "Everything expires"), so the badge engine has
to **re-attest every active badge** on a regular schedule, and revoke badges in
bulk when evidence is withdrawn. Today each `attest` / `revoke` is a separate
transaction. The issuer is supposed to be a **multisig**, so each of those
transactions needs the multisig to collect signatures. For a few hundred
businesses with up to four badges each, that's an operational burden and a
real fee cost. It also tempts operators to use a single hot key as issuer,
which is the exact risk the multisig recommendation exists to avoid.

### Proposed solution

- `attest_batch(entries: Vec<AttestInput>)`, where `AttestInput` is
  `{ subject, badge, level, expires_at, evidence_hash }`. One
  `issuer.require_auth()` for the whole batch.
- `revoke_batch(entries: Vec<RevokeInput>)` with `{ subject, badge }`.
- **All-or-nothing:** every entry is validated with the same rules as
  `attest` / `revoke`. Any failure reverts the whole batch, and the error says
  which rule failed.
- Bounded: `MAX_BATCH` entries (sized from issue 4's cost tests; start at
  25), and a new error `BatchTooLarge` (8). An empty batch is `EmptyBatch` (9).
- Emits the same per-entry `attested` / `revoked` events, so the indexer and
  the event schema don't change.
- Refactor `attest` and `revoke` so the single and batch paths share one
  validated internal function.

### Tasks

- [ ] `types.rs`: `AttestInput`, `RevokeInput`, `MAX_BATCH`; append errors 8 and 9
- [ ] `lib.rs`: `attest_batch`, `revoke_batch`, and the shared internal helpers
- [ ] Tests: happy path; one invalid entry reverts the whole batch, with no records or events from the valid ones; wrong signer; over-limit and empty batches; duplicate `(subject, badge)` in one batch (last one wins, or it's rejected — decide and document); exact auth tree (one issuer auth)
- [ ] Property test: a batch has exactly the same effect as applying its entries one by one, or fails atomically
- [ ] Cost test in issue 4's harness for a full batch
- [ ] Update README §10 function table, `docs/threat-model.md` (P-rows), `docs/testnet-runbook.md`, `CHANGELOG.md`

### Acceptance criteria

- A batch of `MAX_BATCH` valid entries succeeds in one transaction with one issuer authorisation, and emits one event per entry.
- If any entry is invalid, no state changes and no events are emitted.
- The single `attest` / `revoke` entrypoints keep their signatures and behaviour (additive, non-breaking change).
- A full batch fits within the cost budget from issue 4.

---

## 7. Versioned TypeScript bindings package with a CI drift check

**Labels:** `bindings` `ci` `integration` · **Priority:** 🟠 Medium · **Size:** M

### Problem

The backend (`Stellar-Finance-OS-API`, `packages/stellar`) and the app
(`Stellar-Finance-OS-App`, `packages/wallet`) are meant to call the contracts
through generated TypeScript clients (README §7). But `bindings/` holds only a
README. The clients are generated only inside the testnet deploy workflow,
which hasn't been run yet (milestone 7). So:

- there's no versioned package that the other repos can pin;
- nothing checks that the bindings match the current contract interface, so a
  renamed argument or a new error code can break integrations silently;
- contract ids live in `deployments/<network>.json`, separately from the
  clients that need them.

### Proposed solution

- Generate bindings for all three contracts in CI from the built Wasm
  (`./scripts/bindings.sh`), and commit them.
- Add a CI job that rebuilds the Wasm, regenerates the bindings and runs
  `git diff --exit-code bindings/`. A PR that changes a contract interface
  without regenerating bindings fails.
- On a `vX.Y.Z` tag, the release workflow builds and publishes one package per
  contract (or a single scoped package) to GitHub Packages, versioned to match
  the workspace version. Each package includes a small `networks.ts` generated
  from `deployments/*.json`.
- Document how the API and App repos install, pin and upgrade the packages.

### Tasks

- [ ] Make `scripts/bindings.sh` deterministic: pinned CLI version, stable output, no timestamps
- [ ] Commit the generated `bindings/approval-vault`, `bindings/invoice-registry`, `bindings/reputation-registry`
- [ ] Add a `bindings` job to `ci.yml` (Wasm build → regenerate → `git diff --exit-code`)
- [ ] Release workflow: `npm ci && npm run build && npm publish` per package, using `GITHUB_TOKEN` with `packages: write`
- [ ] Generate `networks.ts` (contract ids per network) from `deployments/*.json`
- [ ] Update `bindings/README.md` with install and usage examples (calling `get_policy`, `pay`, `get`)
- [ ] Update README §7 and §8, and `CONTRIBUTING.md` ("regenerate bindings when the interface changes")

### Acceptance criteria

- `bindings/` contains generated clients for all three contracts, and CI fails if they're out of date with the contract code.
- Tagging a release publishes packages whose version equals the tag, and whose contract ids match `deployments/<network>.json` at that tag.
- A short example in `bindings/README.md` type-checks against the published package.
- No secrets are committed. Publishing uses only the workflow's scoped token.

---

## 8. Stateful model-based property tests for the vault and invoices

**Labels:** `testing` `security` `approval-vault` `invoice-registry` · **Priority:** 🔴 High · **Size:** M

### Problem

The vault guards the treasury, but its property tests cover only two
properties, each on a single, freshly built proposal
(`approval-vault/src/proptests.rs`: `executes_iff_threshold_met`,
`policy_validation_matches_spec`). The dangerous bugs in a multisig hide in
**interleavings**: a policy update while payouts are pending, approvals
pruned after an approver is removed, payment and policy proposals sharing one
id sequence, expiry, cancellation, and several proposals competing for one
balance. The example tests cover hand-picked sequences only.

`reputation-registry` already has a model-based test (`state_matches_model`)
that drives random operation sequences against an in-memory model. The vault
and the invoice registry should have the same.

### Proposed solution

Add a stateful property test per contract. It generates random sequences of
operations, applies each to the contract and to a simple Rust model, and
checks invariants after every step.

**approval-vault operations:** `deposit`, `propose`, `approve` (by a random
address, including non-approvers), `execute`, `cancel`,
`propose_policy_update`, `approve_policy_update`, `update_policy`,
`cancel_policy_update`, and advancing time.

**Invariants:**
- Funds leave the vault only through `execute` of a proposal that, at that
  moment, had ≥ `threshold` approvals from the *current* policy and wasn't
  expired.
- Vault balance per token == deposits − executed amounts (conservation).
- A proposal is executed at most once; Executed and Cancelled are terminal.
- Proposal ids are unique across both kinds and strictly increasing.
- The policy is always valid (`1 ≤ threshold ≤ approvers ≤ 20`, no duplicates).
- The stored `approvals` list never exceeds `MAX_APPROVERS`.

**invoice-registry:** random `register` / `pay` / `void` / `close` across
several businesses sharing ids. Invariants: `paid ≤ amount`, payee balance
increases equal the sum of `paid`, terminal states are final, and
`(business, id)` isolation holds.

### Tasks

- [ ] `approval-vault/src/proptests.rs`: an `Op` enum, a strategy, the model, and `vault_state_matches_model`
- [ ] `invoice-registry/src/proptests.rs`: `registry_state_matches_model`
- [ ] Tune case counts so `cargo test` stays under ~30 s in CI. Add an `ignored` long-run variant with more cases, plus a scheduled CI job that runs it nightly
- [ ] If a property fails: fix the bug, keep the shrunk failing case as a regular example test, and note it in `CHANGELOG.md`
- [ ] Map the new properties in `docs/threat-model.md` (V3, V4, V5, V13, R2–R4)
- [ ] Optional stretch: a `cargo-fuzz` target using soroban-sdk's fuzz support for longer, coverage-guided runs

### Acceptance criteria

- Both model-based properties run in `cargo test` and pass with at least 48 cases of up to 30 operations.
- Each listed invariant is asserted after **every** operation, not only at the end.
- The threat model references the new properties next to the threats they cover.
- CI time for the `check` job increases by no more than ~30 s.

---

## 9. TTL archival: restore tooling, docs and tests

**Labels:** `ops` `docs` `testing` `all-contracts` · **Priority:** 🟠 Medium · **Size:** S–M

### Problem

Every proposal, invoice, attestation and badge index lives in **persistent**
storage with a 30-day TTL that is extended only when someone touches the
entry (`packages/common/src/ttl.rs`). Long-lived but quiet records are
normal for this product: an invoice with 60-day terms, a pending payout
nobody has approved yet, or a level-3 badge valid for a year. These can and
will be **archived**. README §5 limitation 4 says only "they can be restored
with `stellar contract restore`". In practice that leaves several gaps:

- there's no script or documented ledger key for any entry, and building the
  key XDR for `Invoice(Address, BytesN<32>)` or `Attestation(Address, Symbol)`
  by hand is error-prone;
- there's no test showing what happens when a contract call touches an
  archived entry, so the backend can't tell "archived" from "not found";
- nothing proactively extends records the business still cares about;
- for badges, archival matters: `get` on an archived attestation can't answer
  at all, even though the badge might be valid.

### Proposed solution

- `docs/ttl.md`: per contract, every `DataKey` variant (vault: `Policy`,
  `NextProposalId`, `Proposal(u64)`, `PolicyProposal(u64)`; registry:
  `Invoice(Address, BytesN<32>)`; reputation: `Issuer`, `PendingIssuer`,
  `Attestation(Address, Symbol)`, `Badges(Address)`). Say which storage type
  each uses, when it's extended, and how to build its key.
- `scripts/restore.sh <network> <contract> <key-kind> <args…>` builds the key
  and runs `stellar contract restore`. `scripts/extend.sh` does the same with
  `stellar contract extend`, for keeping known long-lived records warm.
- Tests that move the ledger past an entry's TTL and assert the observable
  behaviour, so the indexer and backend can handle it.
- Guidance for the backend: before acting on a proposal or invoice idle for
  ~25 days, or on a badge before showing it publicly, extend or restore it.

### Tasks

- [ ] `docs/ttl.md` covering every key, its storage type and TTL rule, with a worked restore example per contract
- [ ] `scripts/restore.sh` and `scripts/extend.sh`, validating input like `deploy.sh` does; dry-run by default
- [ ] Tests per contract: after the TTL has passed, operations on the archived entry fail in a documented way; the instance stays live as long as entrypoints are called
- [ ] Add a "Restoring archived entries" step to `docs/testnet-runbook.md`
- [ ] Update README §5 limitation 4 to link to `docs/ttl.md`; add the TTL mirroring guidance to `docs/events.md`
- [ ] Decide and document whether a permissionless `extend` entrypoint is needed (it isn't strictly needed: anyone can submit an extend-TTL operation)

### Acceptance criteria

- Someone following `docs/ttl.md` can restore an archived invoice, proposal and attestation on testnet using only the scripts in this repo.
- Each contract has at least one test that shows and pins the behaviour on an archived entry.
- `restore.sh` refuses `mainnet` unless `FINANCE_OS_MAINNET_AUDITED=yes` is set, matching `deploy.sh`.
- README §5 limitation 4 links to the new docs.

---

## 10. Approver-gated upgrade path (ADR first)

**Labels:** `architecture` `approval-vault` `security` `breaking-change` · **Priority:** 🟡 Planned · **Size:** L

### Problem

All three contracts are deliberately **not upgradeable** in v1 (README §5;
`docs/threat-model.md` residual risk 5: "Bugs require redeploying and migrating
funds through a normal proposal"). That's a sound default for unaudited code,
but redeploying has costs that grow with every pilot user:

- **Vault:** funds must be moved with a normal M-of-N payout, and every pending
  proposal is lost.
- **Invoice registry:** open and partially paid invoices can't be moved. Clients
  holding the old contract id keep paying the old contract.
- **Reputation registry:** the whole public badge history is lost, and every
  trust profile pointing at the old id breaks.

`CONTRIBUTING.md` already says an upgrade path must be "approver-gated and
reviewed". This issue is that design work.

### Proposed solution

**Step 1 — Architecture Decision Record.** Write `docs/adr/0001-upgrades.md`
comparing:

1. Stay immutable, with a documented migration playbook per contract.
2. **Vault-only upgrades:** `propose_upgrade(new_wasm_hash, expires_at)` →
   approvals → `upgrade(id)`, which calls
   `env.deployer().update_current_contract_wasm(...)`. It uses the same
   M-of-N rules and the **timelock from issue 1**, plus an `upgraded
   { old_wasm_hash, new_wasm_hash }` event.
3. **Registry upgrades** controlled by a designated upgrade authority (for
   example the vault, which would need a generic "call contract" proposal
   type, or a separate multisig account). This includes the trade-off that
   an upgradeable registry is a trust downgrade for clients and badge
   verifiers.

The ADR must also cover storage-layout versioning (a `Version` instance key
and a `migrate` step), how upgrades show up for the indexer, and how
`docs/verifying-builds.md` proves what code is running after an upgrade.

**Step 2 — Implementation**, only after the ADR is reviewed and merged,
starting with the vault.

### Tasks

- [ ] Write `docs/adr/0001-upgrades.md` (context, options, decision, consequences, threat-model impact)
- [ ] Get review from the CODEOWNERS before writing any code
- [ ] Implement the chosen option for the vault: a new proposal kind sharing the id sequence, approvals re-filtered against the current policy, timelock, `upgraded` event, new error codes appended
- [ ] Tests: upgrade to a test Wasm preserves the policy, proposals and balances; a non-approver can't propose; below-threshold and timelocked upgrades fail; expired upgrade proposals fail; the event matches docs; exact auth trees
- [ ] `scripts/verify-deployment.sh` and `docs/verifying-builds.md`: verify the *current* Wasm hash after an upgrade, and record upgrades in `deployments/<network>.json`
- [ ] Update README §3 and §5 ("Not upgradeable in v1" becomes the new policy), `docs/threat-model.md` (new asset: upgrade authority), `SECURITY.md`, `CHANGELOG.md` (major bump)

### Acceptance criteria

- The ADR is merged before implementation starts, and records the decision for **each** contract, including "stays immutable" where that is the choice.
- If upgrades are implemented: no Wasm change is possible without `threshold` current-approver approvals **and** the elapsed timelock, and every upgrade emits an event with both Wasm hashes.
- An upgrade test shows that existing state survives and that the new code runs.
- `verify-deployment.sh` reports the live Wasm hash correctly after an upgrade.
