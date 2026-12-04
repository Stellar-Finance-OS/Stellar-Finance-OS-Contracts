# Backlog

Open work, roughly in the order it should be done. Pick **one** item, comment
on its GitHub issue (or open one) before starting, and follow
[`CONTRIBUTING.md`](CONTRIBUTING.md). When an item is finished, move it to
[`ISSUES.md`](ISSUES.md).

The next round of contract and tooling work is written up in detail, with
tasks and acceptance criteria, in [`PROPOSED_ISSUES.md`](PROPOSED_ISSUES.md).

Every contract item must ship with tests for its happy path **and** every
failure path (README §5), and `./scripts/check.sh` must pass.

## reputation-registry (README §10, milestones 10–12)

| # | Item | Notes |
|---|---|---|

## Operations

| # | Item | Notes |
|---|---|---|
| OPS-1 | Run the testnet deploy workflow (milestone 6) | Needs real approver addresses; fills `deployments/testnet.json` |
| OPS-2 | Merge the generated TypeScript bindings (milestone 7) | Produced by OPS-1's PR |
| OPS-3 | Backend indexer consumes `paid` events (milestone 8) | Lives in `Stellar-Finance-OS-API` |
| OPS-4 | External audit | Required before any mainnet deployment (README §5) |
