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
