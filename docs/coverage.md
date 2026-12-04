# Test coverage report

Generated with `./scripts/coverage.sh` (cargo-llvm-cov 0.9.3, soroban-sdk 29.0.1)
on 2026-12-04 with 239 tests (including 10 property tests). Test and
property-test modules are excluded from the figures.

| File | Lines | Regions | Functions |
|---|---|---|---|
| contracts/approval-vault/src/lib.rs | 100.00% | 99.57% | 100.00% |
| contracts/approval-vault/src/storage.rs | 98.18% | 97.75% | 88.89% |
| contracts/approval-vault/src/types.rs | 0.00% | 0.00% | 0.00% |
| contracts/invoice-registry/src/lib.rs | 100.00% | 99.43% | 100.00% |
| contracts/invoice-registry/src/storage.rs | 95.45% | 97.56% | 80.00% |
| contracts/invoice-registry/src/types.rs | 0.00% | 0.00% | 0.00% |
| contracts/reputation-registry/src/lib.rs | 100.00% | 98.76% | 100.00% |
| contracts/reputation-registry/src/storage.rs | 98.55% | 99.10% | 92.86% |
| contracts/reputation-registry/src/types.rs | 89.47% | 90.00% | 66.67% |
| packages/common/src/amount.rs | 100.00% | 100.00% | 100.00% |
| packages/common/src/ttl.rs | 100.00% | 100.00% | 100.00% |
| **Total** | **98.48%** | **98.43%** | **86.59%** |

## Uncovered lines

Every uncovered line is a `#[contracttype]` / `#[contracterror]` attribute. The
code there is macro-generated (XDR conversion and spec helpers), not
hand-written logic:

- `approval-vault/src/storage.rs:19`: `#[contracttype]` on `DataKey`
- `approval-vault/src/types.rs:10, 17, 26, 48`: attributes on `Policy`, `ProposalStatus`, `Proposal`, `Error`
- `invoice-registry/src/storage.rs:16`: `#[contracttype]` on `DataKey`
- `invoice-registry/src/types.rs:8, 16`: attributes on `InvoiceStatus`, `Invoice`
- `reputation-registry/src/storage.rs:23`: `#[contracttype]` on `DataKey`
- `reputation-registry/src/types.rs:41, 54`: `#[contracttype]` on `Record`, `Attestation`

All hand-written contract logic (`lib.rs` in all three contracts) has 100%
line coverage, and every failure path in README §5 and §10 has a dedicated
test. See [`threat-model.md`](threat-model.md) for the threat → test mapping.
