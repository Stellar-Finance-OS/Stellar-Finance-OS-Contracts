# Stellar Finance OS — Contracts

[![CI](https://github.com/Stellar-Finance-OS/Stellar-Finance-OS-Contracts/actions/workflows/ci.yml/badge.svg)](https://github.com/Stellar-Finance-OS/Stellar-Finance-OS-Contracts/actions/workflows/ci.yml)
![soroban-sdk 29.0.1](https://img.shields.io/badge/soroban--sdk-29.0.1-blue)
![network: testnet only](https://img.shields.io/badge/network-testnet%20only-orange)
![license: Apache-2.0](https://img.shields.io/badge/license-Apache--2.0-blue)
![audit: not audited](https://img.shields.io/badge/audit-not%20audited-red)

Soroban smart contracts that add on-chain guarantees to **Stellar Finance OS**, a treasury and invoicing platform for businesses on Stellar.

| Contract | What it guarantees | Status |
|---|---|---|
| **`approval-vault`** | Treasury funds leave only after **M-of-N approvers** sign off, enforced on-chain rather than by the backend. | ✅ built, tested |
| **`invoice-registry`** | Clients pay invoices **through the contract**, so every payment carries an event that names the exact invoice it settles. | ✅ built, tested |
| **`reputation-registry`** | A business's **payment reputation badges** (e.g. _On-Time Payer_) are publicly verifiable and can only be written by the registered issuer. No business data on-chain. | ✅ built, tested — [§10](#10-contract-reputation-registry) |

- 🗂️ **Open work:** [`BACKLOG.md`](BACKLOG.md) · **Next issues (detailed):** [`PROPOSED_ISSUES.md`](PROPOSED_ISSUES.md) · **Done work:** [`ISSUES.md`](ISSUES.md) · **Changes:** [`CHANGELOG.md`](CHANGELOG.md)
- 🤝 **Contributing:** [`CONTRIBUTING.md`](CONTRIBUTING.md) — start with [First 30 minutes](#first-30-minutes)
- 🔒 **Security:** [`SECURITY.md`](SECURITY.md) · [threat model](docs/threat-model.md) · 🤖 **AI agents:** [`AGENTS.md`](AGENTS.md)

> [!IMPORTANT]
> **Phase 2, testnet only.** The MVP runs on plain Stellar payments with off-chain approvals in the backend. These contracts layer on top once there are pilot users. They have **not been audited** and must not be deployed to mainnet until they are (see [§5](#5-security)).

## About the project

**Stellar Finance OS** is a treasury and invoicing platform for businesses that hold and move money on the Stellar network. A business uses it to:

- **hold its treasury** in stable assets such as USDC, and pay suppliers, staff and partners from it;
- **invoice its clients** and know, exactly and automatically, which invoice each incoming payment settles;
- **build a payment reputation** (for example "pays on time") that other businesses can verify without having to trust the platform.

The platform itself (API, indexer, web app) lives in the two sibling repos below. **This repo holds the Soroban smart contracts** that move the critical guarantees from "the backend promises" to "the chain enforces":

| Without contracts (MVP) | With these contracts |
|---|---|
| Payout approvals are checked by the backend. A backend bug or a compromised admin can move funds. | The **vault** only releases funds after M-of-N approvers sign on-chain. The backend can't bypass it. |
| Incoming payments are matched to invoices by guessing from memo and amount. | Clients pay **through the invoice registry**. Every payment carries an event naming the exact invoice. |
| Reputation is a claim made by the platform. | Badges are **issuer-signed records on-chain** that anyone can verify and that expire automatically. |

### Design principles

- **Minimal on-chain footprint.** Contracts hold only what is needed to enforce a rule: amounts, addresses, statuses and **hashes**. Invoice contents, client records and approval comments stay in the backend. **No personal data on-chain, ever.**
- **No admin keys.** The deployer has no rights after deployment. The vault is controlled by its approvers, invoices by the business that registered them, and badges by the issuer.
- **Events are the integration API.** Every state change emits an event carrying everything the indexer needs, so off-chain mirrors never have to guess.
- **Safe by construction.** Auth is checked first, state is written before any token transfer, arithmetic is checked, errors are explicit codes, and every failure path has a test (see [§5](#5-security)).
- **Stable public surface.** Function signatures, event shapes and error codes are public API. Error codes are append-only, and any change to that surface is a major version bump.
- **Testnet first.** Nothing goes to mainnet before an external audit.

**Part of a three-repo system:**

| Repo | Role |
|---|---|
| **Stellar-Finance-OS-Contracts** (this repo) | Soroban contracts, deployment records, generated TS bindings |
| [Stellar-Finance-OS-API](https://github.com/Stellar-Finance-OS/Stellar-Finance-OS-API) (formerly `Stellar-Finance-OS-Backend`) | API, the event indexer that mirrors contract state, and the badge engine that issues attestations |
| [Stellar-Finance-OS-App](https://github.com/Stellar-Finance-OS/Stellar-Finance-OS-App) (formerly `Stellar-Finance-OS-Web`) | Frontend, wallet integration and public trust profiles |

## Contents

- [About the project](#about-the-project)
1. [How it works](#1-how-it-works) — big picture, per-contract flows, an end-to-end walkthrough, data and roles, under the hood, glossary
2. [Getting started](#2-getting-started)
3. [Contract: `approval-vault`](#3-contract-approval-vault)
4. [Contract: `invoice-registry`](#4-contract-invoice-registry)
5. [Security](#5-security)
6. [Deploying](#6-deploying)
7. [Using this repo from the backend and web](#7-using-this-repo-from-the-backend-and-web)
8. [Development](#8-development)
9. [Project status](#9-project-status)
10. [Contract: `reputation-registry`](#10-contract-reputation-registry)
11. [Contributing](#11-contributing)
12. [Repository standards](#12-repository-standards)
13. [License](#license)

---

## 1. How it works

### The big picture

Three contracts, each guarding one kind of promise, connected by token transfers and read by the backend through events:

```mermaid
flowchart LR
    subgraph People
        Biz[Business]
        Cl[Client]
        Ap[Approvers<br/>M-of-N]
        Pub[Anyone<br/>verifying a profile]
    end

    subgraph Chain["Stellar network (Soroban)"]
        IR[invoice-registry]
        V[approval-vault]
        RR[reputation-registry]
        T[(Token SAC<br/>e.g. USDC)]
    end

    subgraph Backend["Stellar-Finance-OS-API"]
        Idx[Event indexer]
        BE[Badge engine]
        Iss[Issuer multisig]
    end

    App[Stellar-Finance-OS-App<br/>web + wallet]

    Biz -- register invoice --> IR
    Cl -- pay invoice --> IR
    IR -- transfer client → payee --> T
    T -- funds land in --> V
    Ap -- propose / approve / execute --> V
    V -- transfer vault → recipient --> T
    IR -. registered / paid events .-> Idx
    V -. proposed / approved / executed events .-> Idx
    Idx --> BE
    BE -- earned badge + evidence hash --> Iss
    Iss -- attest / revoke --> RR
    RR -. attested / revoked events .-> Idx
    Pub -- get / badges --> RR
    App --> Biz
    App --> Ap
    App --> Pub
```

- **Money only moves through the token contract.** The registry never holds funds: a payment goes straight from the client to the invoice's `payee`. The vault holds funds and releases them only through `execute`.
- **The backend never has custody or special rights over the contracts.** It reads events and computes badges. Businesses, clients and approvers sign their own calls with their own keys, through the app's wallet integration.
- **Reputation is computed off-chain, recorded on-chain.** The badge engine decides, the issuer multisig signs, and the registry makes the result public and tamper-evident.

### Paying out from the treasury (`approval-vault`)

The vault holds the organisation's tokens, such as USDC via its Stellar Asset Contract. Any approver can propose a payment, and it executes only once enough approvers agree.

```mermaid
sequenceDiagram
    participant A as Approver A
    participant B as Approver B
    participant V as approval-vault
    participant T as Token (SAC)
    participant R as Recipient

    A->>V: propose(token, to, amount, memo_ref, expires_at)
    Note over V: Proposal #7 Pending, 1 approval (A)
    B->>V: approve(7)
    Note over V: 2 approvals ≥ threshold 2
    A->>V: execute(7), callable by anyone
    V->>V: mark Executed (state first)
    V->>T: transfer(vault → to, amount)
    T-->>R: funds arrive
```

`memo_ref` is a hash of the backend's `PaymentRequest` id. It links the on-chain proposal to the off-chain record without putting business data on-chain.

### Getting paid (`invoice-registry`)

The business registers an invoice by its hash. The client pays through the contract, which forwards the funds to the invoice's `payee` (the business itself, or e.g. its `approval-vault`) and emits a `paid` event naming the invoice. The backend indexer uses that event to mark the invoice paid. No guessing from memos or amounts.

```mermaid
sequenceDiagram
    participant Biz as Business
    participant IR as invoice-registry
    participant C as Client
    participant T as Token (SAC)
    participant Idx as Backend indexer

    Biz->>IR: register(business, id, token, amount, content_hash, payee)
    C->>IR: pay(business, id, amount)
    IR->>IR: update paid / status (state first)
    IR->>T: transfer(client → payee, amount)
    IR-->>Idx: event paid {id, business, payer, amount, total_paid}
    Idx->>Idx: mark invoice Paid
```

Only hashes and the payable amount go on-chain. **Never put customer names, descriptions or other personal data on-chain.**

### Proving reputation (`reputation-registry`)

The backend's badge engine decides from verified payment history whether a business earned a badge. The issuer multisig then records it on-chain, and anyone can verify it without trusting the backend.

```mermaid
sequenceDiagram
    participant BE as Badge engine (backend)
    participant I as Issuer (multisig)
    participant RR as reputation-registry
    participant V as Anyone (e.g. trust profile)

    BE->>I: on_time earned, level 2, evidence hash
    I->>RR: attest(subject, on_time, 2, expires_at, evidence_hash)
    RR-->>BE: event attested {badge, level, issued_at, expires_at, evidence_hash}
    V->>RR: get(subject, on_time)
    RR-->>V: Attestation {level 2, expired: false}
```

Only the badge id, level, dates and a hash of the evidence go on-chain. No amounts, counterparties or invoice details.

### End to end: one invoice, from issue to payout to reputation

A worked example tying the three contracts together. **Acme** is a business with a 2-of-3 vault (approvers Alice, Bob, Carol). **Client Co** owes Acme 500 USDC.

1. **Set up (once).** Acme's vault is deployed with `__constructor([alice, bob, carol], 2)`. The registries are shared contracts deployed once per network ([§6](#6-deploying)); their ids live in `deployments/<network>.json`.
2. **Issue the invoice.** The backend stores the invoice document and computes two hashes: `id` (salted, so it can't be guessed) and `content_hash` (of the PDF). Acme signs `register(acme, id, USDC, 500, content_hash, payee = acme_vault)`. The invoice is now **Open** with `paid = 0`, and the `registered` event tells the indexer where payments will go.
3. **Client pays, in two parts.** Client Co signs `pay(client, acme, id, 200)`, then `pay(client, acme, id, 300)`. Each call checks the invoice is Open and that the total won't exceed 500, updates `paid` **before** moving tokens, then transfers USDC **straight from Client Co to Acme's vault**. Each emits `paid { business, payer, amount, total_paid }`. The second payment flips the invoice to **Paid**. The indexer marks the invoice paid from the event alone; no memo parsing, no amount guessing. Paying more than is owed fails with `Overpayment`.
4. **Pay a supplier from the treasury.** Alice signs `propose(alice, USDC, supplier, 300, memo_ref, expires_at)`, where `memo_ref` is the hash of the backend's payment request. Her approval counts automatically. Bob signs `approve(bob, id)`: 2 of 3, threshold met. Anyone can now call `execute(id)`. The vault re-checks the approvals against the **current** approver set, checks its balance, marks the proposal Executed, then transfers 300 USDC to the supplier.
5. **Earn a badge.** Over the following months the badge engine sees, from `paid` events and its own records, that Acme settles its *own* supplier invoices on time. It produces evidence, hashes it, and the issuer multisig signs `attest(acme, on_time, 2, expires_at, evidence_hash)`.
6. **Anyone verifies.** A prospective partner opens Acme's public trust profile in the app, which calls `get(acme, on_time)` on the registry: level 2, `expired: false`, signed by the issuer whose address is published. If the evidence later turns out to be wrong, the issuer calls `revoke`, and the badge disappears for everyone at once.

What the chain guarantees along the way: funds can't leave the vault without two approvers; a payment can't be credited to the wrong invoice or the wrong business; an invoice can't be overpaid or voided after money arrived; and a badge can't be written by anyone but the issuer, nor look current after it expires.

### What lives on-chain and what stays off-chain

| Data | On-chain (contracts) | Off-chain (backend) |
|---|---|---|
| Treasury balances and payouts | Token balances, proposals (token, recipient, amount, expiry, approvals, status) | Payment request details, approver comments, accounting |
| Approver policy | Approver addresses, threshold | Names and roles of the people behind the addresses |
| Invoices | `(business, id)`, token, amount, `paid`, status, `content_hash`, payee | The invoice document, line items, client name and contact details |
| Payments | `paid` events (payer, amount, running total) | Reconciliation, receipts, notifications |
| Reputation | Badge id, level, `issued_at`, `expires_at`, `evidence_hash`, issuer | Badge rules, the evidence itself, the computation |

The link between the two worlds is always a **hash**:

| Hash | Computed from | Used in |
|---|---|---|
| `memo_ref` | The backend `PaymentRequest` id | `approval-vault` proposals |
| Invoice `id` | Invoice number + a backend-held salt | `invoice-registry` key (with `business`) |
| `content_hash` | The invoice document (e.g. the PDF) | `invoice-registry`; lets anyone check a document matches |
| `evidence_hash` | The evidence behind a badge | `reputation-registry` attestations |

### Who controls what

| Role | Can | Cannot |
|---|---|---|
| **Approver** (in the vault policy) | Propose, approve and cancel payouts and policy changes | Move funds alone; act once removed from the policy (their past approvals stop counting) |
| **Anyone** | Call `execute` / `update_policy` once approvals are in; read every view | Skip the threshold, expiry or balance checks |
| **Business** | Register its own invoices; `void` / `close` them | Touch another business's invoices; void an invoice that has received money |
| **Payee** (e.g. the vault) | Receive payments for an invoice | Void, close or redirect the invoice |
| **Client / payer** | Pay any Open invoice from its own account | Overpay; pay from someone else's account |
| **Issuer** (multisig) | Attest and revoke badges; propose a new issuer | Transfer badges; skip expiry, level or badge-id rules |
| **Subject** (badge holder) | Hold and show its badges | Write, extend or move its own badges |
| **Deployer** | Deploy the contracts | Anything after deployment (there is no admin) |

### Under the hood

**What every state-changing call does, in this order:**

1. `require_auth()` on the address that must sign (approver, business, payer or issuer).
2. Extend the contract instance's TTL.
3. Validate inputs: positive amounts, known badge ids, levels, expiry in the future, the caller's role.
4. Read and write state, with checked arithmetic. **State is written before any token transfer**, so a re-entrant or failing token can't leave the contract half-updated. A failed transfer reverts the whole transaction.
5. Call the token contract's `transfer`, if money moves.
6. Emit the event last, so an event always describes a change that actually happened.

**Storage layout:**

| Contract | Instance storage (lives with the contract) | Persistent storage (one entry per record) |
|---|---|---|
| `approval-vault` | `Policy`, `NextProposalId` | `Proposal(id)`, `PolicyProposal(id)` (one shared id sequence) |
| `invoice-registry` | (none) | `Invoice(business, id)` |
| `reputation-registry` | `Issuer`, `PendingIssuer` | `Attestation(subject, badge)`, `Badges(subject)` (at most 16 ids) |

**TTL (archival):** Soroban archives entries whose time-to-live runs out. Every entrypoint extends the instance, and every read or write of a record extends that record, to about 30 days (`packages/common/src/ttl.rs`). Anything in active use never gets archived. Records untouched for about 30 days may be archived; they're not lost and can be restored with `stellar contract restore`.

**Bounded by design:** at most 20 approvers, at most 16 badge ids per subject, and approval lists pruned of removed approvers. Every loop in the contracts has a fixed upper bound, so the work per call doesn't grow as data accumulates. Measuring the worst cases against network limits is [issue 4](PROPOSED_ISSUES.md#4-resource-cost-regression-tests-for-worst-case-calls).

**Lifecycles at a glance:**

| Record | States | Terminal |
|---|---|---|
| Payout / policy proposal | Pending → Executed, or Pending → Cancelled. "Expired" is `now >= expires_at` (can only be cancelled) | Executed, Cancelled |
| Invoice | Open → Paid (fully paid), Open → Void (nothing paid), Open → Closed (partially paid) | Paid, Void, Closed |
| Badge | Absent → Active (`attest`) → Expired (time passes) → Active again (re-attest); any → Absent (`revoke`) | (none; badges can be re-attested) |

### Glossary

| Term | Meaning |
|---|---|
| **Soroban** | Stellar's smart-contract platform. Contracts are written in Rust and compiled to Wasm. |
| **SAC** (Stellar Asset Contract) | The built-in token contract that exposes a classic Stellar asset (e.g. USDC) through the standard token interface. |
| **M-of-N / threshold** | A payout needs approvals from `M` (= `threshold`) of the `N` addresses in the vault's approver set. |
| **Proposal** | A pending payout or policy change waiting for approvals. Payout and policy proposals share one id sequence. |
| **Payee** | The address an invoice's payments go to: the business itself, or e.g. its vault. |
| **Subject** | The address a badge belongs to. |
| **Issuer** | The single address (ideally a multisig) allowed to write badges. Rotated in two steps. |
| **TTL** | Time-to-live of a storage entry. Entries are archived when it runs out, and can be restored. |
| **Event** | A record a contract emits on every state change. The backend indexer mirrors contract state from events. |
| **Ledger timestamp** | The network's clock. All expiry checks (`now >= expires_at`) use it, never the caller's clock. |

---

## 2. Getting started

### Prerequisites

| Tool | Version | Notes |
|---|---|---|
| Rust | **1.99.1** (pinned) | `rust-toolchain.toml` pins it and installs the `wasm32v1-none` target, `rustfmt` and `clippy`. Pinned for reproducible Wasm |
| [Stellar CLI](https://developers.stellar.org/docs/tools/cli) | **≥ 25.2** (CI uses 28.1.0) | Needed to build Wasm, deploy, and generate bindings. Not needed for tests |
| `jq` | any | Used by `deploy.sh` |
| `cargo-llvm-cov` | optional | Only for `./scripts/coverage.sh` |

> [!NOTE]
> Building the Stellar CLI from source needs about 8 GB of RAM. On small machines, install a [prebuilt release](https://github.com/stellar/stellar-cli/releases) or deploy through the GitHub workflow (see [§6](#6-deploying)).

### Run the tests

```bash
git clone https://github.com/Stellar-Finance-OS/Stellar-Finance-OS-Contracts.git
cd Stellar-Finance-OS-Contracts
./scripts/check.sh        # cargo fmt --check, clippy -D warnings, cargo test
```

### Build the contracts

```bash
./scripts/build.sh        # wraps `stellar contract build`
# → target/wasm32v1-none/release/approval_vault.wasm
# → target/wasm32v1-none/release/invoice_registry.wasm
# → target/wasm32v1-none/release/reputation_registry.wasm
```

> [!WARNING]
> soroban-sdk ≥ 29 deliberately refuses a plain `cargo build --target wasm32v1-none`. Always build through the Stellar CLI, which post-processes the contract spec. A raw cargo Wasm must never be deployed.

### Repository layout

```
├── contracts/
│   ├── approval-vault/src/     # lib.rs (entrypoints) · types.rs · storage.rs · events.rs · test.rs
│   ├── invoice-registry/src/   # same layout
│   └── reputation-registry/src/ # same layout — see §10
├── packages/common/            # shared TTL policy + amount validation
├── bindings/                   # generated TypeScript clients (do not edit)
├── deployments/                # <network>.json: contract ids + Wasm hashes
├── docs/                       # threat model, coverage, events, testnet runbook, build verification
├── scripts/                    # build · check · coverage · deploy · bindings
├── .github/workflows/          # ci.yml · deploy-testnet.yml
└── AGENTS.md                   # rules for AI agents working in this repo
```

---

## 3. Contract: `approval-vault`

Holds an organisation's treasury tokens. Every outgoing payment is a proposal that needs `threshold` approvals from the current approver set before it can execute. Changing the approver set itself goes through the same M-of-N process.

### Proposal lifecycle

```mermaid
stateDiagram-v2
    [*] --> Pending: propose (proposer's approval counts)
    Pending --> Pending: approve
    Pending --> Executed: execute, if approvals ≥ threshold and not expired
    Pending --> Cancelled: cancel (any approver, even after expiry)
    Executed --> [*]
    Cancelled --> [*]
```

A proposal is **expired** once the ledger timestamp is at or past `expires_at`. Expired proposals can't be approved or executed, only cancelled.

### Functions

**Payments**

| Function | Who can call | What it does |
|---|---|---|
| `__constructor(approvers, threshold)` | deployer (once) | Sets the initial policy |
| `deposit(from, token, amount)` | `from` | Moves tokens into the vault |
| `propose(proposer, token, to, amount, memo_ref, expires_at) → u64` | an approver | Creates a Pending proposal. The proposer's approval counts |
| `approve(approver, id)` | an approver | Adds an approval |
| `execute(id)` | **anyone** | Pays out once there are enough approvals |
| `cancel(caller, id)` | an approver | Cancels a Pending proposal |

**Changing approvers**

| Function | Who can call | What it does |
|---|---|---|
| `propose_policy_update(proposer, new_approvers, new_threshold, expires_at) → u64` | an approver | Proposes a new approver set and threshold |
| `approve_policy_update(approver, id)` | an approver | Adds an approval |
| `update_policy(id)` | **anyone** | Applies the new policy once enough *current* approvers agree |
| `cancel_policy_update(caller, id)` | an approver | Cancels a Pending policy proposal |

**Views:** `get_policy()`, `get_proposal(id)`, `get_policy_proposal(id)`, `balance(token)`

### Rules worth knowing

- **Policy limits.** 1 ≤ `threshold` ≤ number of approvers, at most **20** approvers, no duplicates. These are checked at construction and on every policy proposal.
- **Approvals only count while the approver is still in the policy.** If someone is removed, their approvals on pending proposals stop counting immediately, and they are pruned from the list on the next `approve`.
- **Payment and policy proposals share one id sequence**, so a `proposal_id` in an event is never ambiguous.
- **`execute` checks the vault balance first** and fails with `InsufficientBalance` instead of a host error.
- **`expires_at` must be in the future** when proposing.
- **`token` must be a real token contract.** `propose` checks it answers `decimals()`, so a bad token fails before anyone approves.

### Events

Topics: `[<event name>, proposal_id]` (for `deposited`: `[deposited, token]`). Data: a map of the fields below. Every event carries enough data for the indexer to update its mirror without a follow-up `get_*` read.

| Event | Data | Emitted by |
|---|---|---|
| `deposited` | `from`, `amount` (topic: `token`) | `deposit` |
| `proposed` | `proposer`, `token`, `to`, `amount`, `memo_ref`, `expires_at` | `propose` |
| `policy_proposed` | `proposer`, `approvers`, `threshold`, `expires_at` | `propose_policy_update` |
| `approved` | `approver`, `approvals` (count after pruning) | `approve`, `approve_policy_update` |
| `executed` | `token`, `to`, `amount` | `execute` |
| `cancelled` | `cancelled_by` | `cancel`, `cancel_policy_update` |
| `policy_updated` | `approvers`, `threshold` | `update_policy` |

### Errors

| Code | Name | Meaning |
|---|---|---|
| 1 | `InvalidThreshold` | `threshold` is 0 or exceeds the number of approvers |
| 2 | `DuplicateApprover` | The same address appears twice in the approver list |
| 3 | `NotApprover` | Caller isn't in the current approver set |
| 4 | `InvalidAmount` | `amount <= 0` |
| 5 | `ProposalNotFound` | No proposal of that kind with that id |
| 6 | `NotPending` | Proposal already executed or cancelled |
| 7 | `AlreadyApproved` | This approver already approved |
| 8 | `Expired` | `now >= expires_at` |
| 9 | `InvalidExpiry` | `expires_at` isn't in the future |
| 10 | `ThresholdNotMet` | Not enough valid approvals yet |
| 11 | `ArithmeticOverflow` | Id counter overflow |
| 12 | `TooManyApprovers` | More than 20 approvers |
| 13 | `InsufficientBalance` | Vault holds less than the proposal amount |
| 14 | `InvalidToken` | `token` doesn't implement the token interface |

### Example (Stellar CLI)

```bash
VAULT=$(jq -r .approvalVault deployments/testnet.json)
USDC=<USDC SAC contract id>
MEMO=$(printf 'payment-request-123' | sha256sum | cut -d' ' -f1)

# Approver alice proposes paying 100 USDC (7 decimals), valid for 24h
stellar contract invoke --id $VAULT --source-account alice --network testnet -- \
  propose --proposer alice --token $USDC --to <G...recipient> \
  --amount 1000000000 --memo_ref $MEMO --expires_at $(( $(date +%s) + 86400 ))

# Approver bob approves proposal 0, then anyone executes it
stellar contract invoke --id $VAULT --source-account bob --network testnet -- approve --approver bob --id 0
stellar contract invoke --id $VAULT --source-account bob --network testnet -- execute --id 0
```

---

## 4. Contract: `invoice-registry`

Lets a business register invoices on-chain and lets clients pay through the contract, so matching a payment to its invoice is exact.

### Invoice lifecycle

```mermaid
stateDiagram-v2
    [*] --> Open: register
    Open --> Open: pay (partial)
    Open --> Paid: pay (paid == amount)
    Open --> Void: void (only if nothing paid)
    Open --> Closed: close (only if partially paid)
    Paid --> [*]
    Void --> [*]
    Closed --> [*]
```

### Functions

| Function | Who can call | What it does |
|---|---|---|
| `register(business, id, token, amount, content_hash, payee)` | `business` | Creates an Open invoice paid out to `payee`. `payee` may equal `business` or be any address/contract (e.g. the vault id from `deployments/<network>.json`), but not the registry. `token` must be a real token contract |
| `pay(payer, business, id, amount)` | `payer` | Sends `amount` from payer to the invoice's `payee` for `business`'s invoice `id`. Partial payments are fine. **Overpaying is rejected** |
| `void(business, id)` | the invoice's own business | Voids an Open invoice that has received nothing |
| `close(business, id)` | the invoice's own business | Closes an Open invoice that is partially paid (`paid > 0`). Terminal; later payments fail with `NotOpen`. Zero-paid invoices use `void` |
| `get(business, id)` | anyone | Returns the invoice |

`id` and `content_hash` are 32-byte hashes generated by the backend. An invoice is identified by the pair **`(business, id)`**: the same `id` registered by two businesses is two independent invoices, and `pay` only ever pays that `business`'s invoice. Payments go straight to the invoice's `payee`; the contract never holds funds. `business` is the controller (`register`, `void`, `close`); the `payee` has no control over the invoice.

### Events

Topics: `[<event name>, id]`. Data: a map of the fields below. Key invoices by `(business, id)` in the indexer.

| Event | Data | Emitted by |
|---|---|---|
| `registered` | `business`, `token`, `amount`, `content_hash`, `payee` | `register` |
| `paid` | `business`, `payer`, `amount`, `total_paid` (funds went to the registered `payee`) | `pay` |
| `voided` | `business` | `void` |
| `closed` | `business`, `paid`, `outstanding` | `close` |

The backend uses `paid` as its `contract_event` payment-match method. Only trust `paid` events for **allow-listed token contracts** (see [§5](#5-security)).

### Errors

| Code | Name | Meaning |
|---|---|---|
| 1 | `InvoiceExists` | This `business` already registered that `id` |
| 2 | `InvoiceNotFound` | No invoice for that `(business, id)` |
| 3 | `InvalidAmount` | `amount <= 0` |
| 4 | `NotOpen` | Invoice is already Paid, Void or Closed |
| 5 | `Overpayment` | Payment would push `paid` above `amount` |
| 6 | `AlreadyPaid` | Can't void: payments already received |
| 7 | `ArithmeticOverflow` | `paid + amount` overflowed `i128` |
| 8 | `InvalidToken` | `token` doesn't implement the token interface |
| 9 | `NotBusiness` | Reserved, no longer returned (another business's invoice is `InvoiceNotFound`) |
| 10 | `NothingPaid` | Can't close: nothing paid yet (use `void`) |
| 11 | `InvalidPayee` | `payee` is the registry itself (the registry never holds funds) |

### Example (Stellar CLI)

```bash
REGISTRY=$(jq -r .invoiceRegistry deployments/testnet.json)
# Salt the id with a backend-held secret so it can't be guessed from the invoice number.
ID=$(printf '%s' "invoice-2026-0042:$INVOICE_ID_SALT" | sha256sum | cut -d' ' -f1)
DOC=$(sha256sum invoice.pdf | cut -d' ' -f1)

stellar contract invoke --id $REGISTRY --source-account acme --network testnet -- \
  register --business acme --id $ID --token $USDC --amount 5000000000 --content_hash $DOC --payee acme

stellar contract invoke --id $REGISTRY --source-account client --network testnet -- \
  pay --payer client --business acme --id $ID --amount 5000000000
```

---

## 5. Security

### Requirements

These are acceptance criteria for every change, not suggestions:

- Every state-changing function calls `require_auth()` on the right address.
- Checked arithmetic everywhere, and `amount <= 0` is rejected. *Enforced by workspace clippy lints (`arithmetic_side_effects`, `cast_possible_truncation`, `unwrap_used`, `panic`).*
- No re-entrancy assumptions: state is written **before** calling the token contract.
- Persistent entries (proposals, invoices, attestations) get their TTL extended on every read and write so they aren't archived while in use. The strategy is documented in each `storage.rs` and in `packages/common/src/ttl.rs`.
- Explicit `#[contracterror]` enums only. No `panic!` with strings.
- A test for every failure path: wrong signer, double approval, expired proposal, threshold not met, overpayment, void-after-payment, unknown token.
- **No mainnet deployment without an external audit.** Stellar runs an audit programme for ecosystem projects; check current eligibility when applying.
- Not upgradeable in v1 unless a deliberate, approver-gated upgrade path is designed and reviewed.

### Known limitations

Full analysis is in [`docs/threat-model.md`](docs/threat-model.md).

1. **Token trust.** `approval-vault` and `invoice-registry` accept any token contract. Consumers must allow-list token ids (e.g. the USDC SAC).
2. **Invoice-id squatting (mitigated).** Invoices are keyed by `(business, id)`, so registering someone else's `id` creates a separate invoice that a client paying the real business never touches, and cannot block that business's own registration. The remaining nuisance: a squatter can clutter the registry with invoices under their own address. Salting ids in the backend is still good hygiene but is no longer needed for payment safety. Clients and the indexer must always pass and match the `business` they intend to pay.
3. **Approver key loss.** If enough keys are lost that `threshold` can't be reached, funds are stuck. Keep `threshold` below the approver count.
4. **TTL archival.** Entries idle for about 30 days may be archived. They can be restored with `stellar contract restore`.
5. **Issuer trust (reputation).** The registry proves *who* issued a badge, not that the rules were fair. Check `issuer()` against the published issuer and use a multisig account.

---

## 6. Deploying

> [!CAUTION]
> **Testnet only.** `deploy.sh mainnet` refuses to run unless `FINANCE_OS_MAINNET_AUDITED=yes` is set, and that must only happen after an external audit.

### Option A: GitHub Actions (recommended)

No local Stellar CLI needed.

1. Go to **Actions → Deploy (testnet) → Run workflow**.
2. Enter the vault approvers as a JSON array, e.g. `["GABC…","GDEF…"]`, the threshold, and the `reputation-registry` issuer address.

The workflow runs the tests, builds, deploys with a throwaway Friendbot-funded deployer, smoke-tests `get_policy` and the registry's `issuer()`, regenerates `bindings/`, and **opens a PR** with the updated `deployments/testnet.json`.

The deployer key has no special rights: there is no admin. Control of the vault belongs to the approvers you pass in, and control of badges to the issuer.

### Option B: locally

```bash
stellar keys generate deployer --network testnet --fund     # once; never commit identities

STELLAR_ACCOUNT=deployer \
VAULT_APPROVERS='["GABC…","GDEF…"]' \
VAULT_THRESHOLD=2 \
REPUTATION_ISSUER=GXYZ… \
./scripts/deploy.sh testnet

./scripts/bindings.sh                                        # regenerate TS clients
```

`deploy.sh` validates the approver list, threshold and issuer before spending fees, uploads all three Wasm files, deploys, and writes `deployments/testnet.json`. The file format is described in [`deployments/README.md`](deployments/README.md).

For a full hands-on walkthrough of every flow on testnet, see [`docs/testnet-runbook.md`](docs/testnet-runbook.md). To prove a deployed contract was built from a given commit, see [`docs/verifying-builds.md`](docs/verifying-builds.md).

---

## 7. Using this repo from the backend and web

| Output | Used by | How |
|---|---|---|
| [`deployments/<network>.json`](deployments/README.md) | backend | Read via `CONTRACT_DEPLOYMENTS_PATH` |
| [`bindings/`](bindings/README.md) (TypeScript) | backend `packages/stellar`, web `packages/wallet` | Package or git dependency |
| Events ([§3](#events), [§4](#events-1), [§10](#events-2)) | backend indexer | The tables above are the contract. [`docs/events.md`](docs/events.md) has the topic filters (base64 XDR) and mirroring rules |

### Versioning

Releases are tagged with semver. **Changing an event shape, a function signature, or an error code is a major version bump**, because the indexer and bindings depend on them. Error codes are append-only: never renumber.

---

## 8. Development

| Command | What it does |
|---|---|
| `./scripts/check.sh` | Merge guard, `cargo fmt --check`, `clippy -D warnings`, `cargo test`, the same gate CI runs |
| `./scripts/build.sh` | Builds optimized Wasm via `stellar contract build` |
| `./scripts/coverage.sh [--html]` | Coverage report (excludes test modules) |
| `./scripts/deploy.sh testnet` | Deploys and writes `deployments/testnet.json` |
| `./scripts/bindings.sh` | Regenerates `bindings/` |
| `./scripts/verify-deployment.sh testnet` | Checks the on-chain Wasm hashes against the deployment record and local build |

**CI** (`.github/workflows/ci.yml`) runs on every push and PR: the check gate, a `stellar contract build` with a 64 KiB size limit, a coverage job (HTML report as an artifact), and `cargo audit`. Pushing a `vX.Y.Z` tag runs **Release**, which publishes every contract's Wasm file with `SHA256SUMS`.

**Testing conventions:**
- Auth is mocked **explicitly per call**. `mock_all_auths()` is only allowed in a test whose name says so, so auth bugs can't hide.
- Wrong-signer tests sign with a different address and expect a host auth failure.
- `env.events().all()` only holds the latest call's events, so assert on events right after the call under test.
- Property tests (`proptests.rs`, via `proptest`) check invariants over random inputs: M-of-N execution, policy validation, `paid <= amount`, and that a revoked badge is never returned.

See [`CONTRIBUTING.md`](CONTRIBUTING.md) for the PR process and what counts as a breaking change, and [`SECURITY.md`](SECURITY.md) to report a vulnerability privately.

### Working with AI agents

Read [`AGENTS.md`](AGENTS.md) first. It has the rules (tests for every failure path, no secrets, testnet only, run the gate before declaring done) and the repo's conventions. Prompt template:

```
You are working in Stellar-Finance-OS-Contracts. Read README.md and AGENTS.md first.
Task: <what to change>. Follow the function tables (§3, §4, §10) and security requirements (§5) exactly.
Deliver: contract code + tests for every failure path. List any deviations from the README.
```

---

## 9. Project status

| # | Milestone | Status |
|---|---|---|
| 1 | Workspace, `common` crate, scripts, CI | ✅ Done |
| 2 | `approval-vault`: constructor, deposit | ✅ Done |
| 3 | `approval-vault`: propose / approve / execute / cancel + events | ✅ Done |
| 4 | `approval-vault`: policy update via threshold | ✅ Done |
| 5 | `invoice-registry`: register / pay / void + events | ✅ Done |
| 6 | Testnet deployment | 🟡 Workflow ready, not yet run (`deployments/testnet.json` is empty) |
| 7 | TypeScript bindings | 🟡 Generated by the deploy workflow, not yet run |
| 8 | Backend indexer consumes `paid` events | ⬜ In the backend repo |
| 9 | Audit prep | ✅ [Threat model](docs/threat-model.md) · [coverage report](docs/coverage.md) (100% of contract logic) · 239 tests incl. 10 property tests |
| 10 | `reputation-registry`: constructor, attest / revoke / get + events | ✅ Done |
| 11 | `reputation-registry`: issuer rotation, TTL, failure-path + property tests | ✅ Done |
| 12 | Deploy workflow + bindings include `reputation-registry` | ✅ Done (not yet run; see milestone 6) |
| — | External audit | ⬜ Required before mainnet |

### Pinned versions

| Item | Version | Why |
|---|---|---|
| `soroban-sdk` | 29.0.1 | Latest stable at implementation time (30.x was RC) |
| Rust toolchain | 1.99.1 | Same commit → same Wasm bytes → same on-chain hash |
| Rust target | `wasm32v1-none` | Current target required by the Stellar CLI |
| Stellar CLI (CI) | 28.1.0 | soroban-sdk 29 requires ≥ 25.2.0 |

Stellar protocol releases move quickly. When upgrading, follow the current [Stellar developer docs](https://developers.stellar.org) over anything pinned here.

---

## 10. Contract: `reputation-registry`

> [!NOTE]
> **Implemented, testnet only, not audited.** Function names, events and error codes below are now public API: the [versioning rules](#versioning) apply. Deviations from the original design proposal are listed at the end of this section.

Stores **payment reputation badges** for businesses so anyone can verify them on-chain. The backend's badge engine decides *whether* a business earned a badge from its verified payment history (rules in the [backend README §17](https://github.com/Stellar-Finance-OS/Stellar-Finance-OS-API#17-trust-ladder--onboarding--payment-reputation)); this contract records the result.

| Badge id (`Symbol`) | Meaning | Levels |
|---|---|---|
| `on_time` | Pays invoices from other businesses on time | 1–3 |
| `payee` | Verified payee: paid by many distinct payers | 1–3 |
| `books` | Clean Books: consecutive months reconciled | 1–3 |
| `volume` | Volume tier (tier only, never an amount) | 1–3 |

### Badge lifecycle

```mermaid
stateDiagram-v2
    [*] --> Active: attest (issuer)
    Active --> Active: attest again (replaces level, dates, evidence)
    Active --> Expired: time passes (now >= expires_at)
    Expired --> Active: attest again (renews)
    Active --> [*]: revoke (issuer)
    Expired --> [*]: revoke (issuer)
```

`get` returns an expired badge with `expired: true`, so "lapsed" and "never held" stay distinguishable. After `revoke`, `get` returns nothing.

### Design rules

- **Records, not tokens.** There is no `transfer`: a badge belongs to its `subject` address and can't be sold or moved.
- **Only the issuer writes.** `attest` and `revoke` require the stored `issuer`'s auth. The issuer should itself be an `approval-vault`-style multisig, not a single key.
- **Everything expires.** Each attestation has `expires_at`; `get` reports an expired badge as expired, so stale reputation never looks current.
- **No business data on-chain.** Only `badge`, `level`, `issued_at`, `expires_at` and `evidence_hash` (a SHA-256 of the evidence the backend keeps privately). No amounts, counterparties or invoice details.

### Functions

| Function | Who can call | What it does |
|---|---|---|
| `__constructor(issuer)` | deployer (once) | Sets the issuer address |
| `attest(subject, badge, level, expires_at, evidence_hash)` | issuer | Creates or replaces the subject's badge. `level` 1–3, `expires_at` in the future |
| `revoke(subject, badge)` | issuer | Removes a badge (e.g. evidence later found invalid) |
| `get(subject, badge) → Option<Attestation>` | anyone | Returns the attestation, with `expired: bool` |
| `badges(subject) → Vec<Symbol>` | anyone | Badge ids held by a subject (bounded: at most 16) |
| `propose_issuer(new_issuer)` / `accept_issuer(new_issuer)` | current issuer / new issuer | Two-step issuer rotation so a typo can't lock the registry |
| `issuer()` | anyone | Current issuer |

### Events

Topics: `[<event name>, subject]` (for `issuer_changed`, which has no subject: just `[issuer_changed]`). Data: a map of the fields below. Topic filters are in [`docs/events.md`](docs/events.md).

| Event | Data | Emitted by |
|---|---|---|
| `attested` | `badge`, `level`, `issued_at`, `expires_at`, `evidence_hash` | `attest` |
| `revoked` | `badge` | `revoke` |
| `issuer_changed` | `old_issuer`, `new_issuer` | `accept_issuer` |

### Errors

| Code | Name | Meaning |
|---|---|---|
| 1 | `NotIssuer` | Reserved, not returned: a non-issuer signer is a host auth failure |
| 2 | `InvalidLevel` | `level` outside 1–3 |
| 3 | `InvalidExpiry` | `expires_at` isn't in the future |
| 4 | `UnknownBadge` | `badge` isn't one of the ids above |
| 5 | `BadgeNotFound` | Nothing to revoke |
| 6 | `TooManyBadges` | Subject would exceed 16 badge ids |
| 7 | `NoPendingIssuer` | `accept_issuer` without a matching proposal |

### Security requirements

Everything in [§5](#5-security) applies, plus: a test for every failure path above (wrong signer on `attest`/`revoke`, level 0 and 4, past expiry, unknown badge, revoking a missing badge, accepting without a proposal); TTL extended on every read and write like the other contracts; a property test that `get` never returns an unexpired badge after `revoke`.

**Known limitation:** the registry proves *who* issued a badge, not that the issuer's rules were fair. That trust lives in the published badge rules and the issuer multisig.

### Rules worth knowing

- **Expired means `now >= expires_at`**, the same rule as vault proposals. An expired badge is still returned by `get` (with `expired: true`) and listed by `badges`, so "lapsed" and "never held" stay distinguishable. Re-attesting renews it.
- **Re-attesting replaces.** A subject holds at most one attestation per badge id; `attest` overwrites `level`, `issued_at`, `expires_at` and `evidence_hash`.
- **`revoke` deletes.** Afterwards `get` returns `None` and `badges` no longer lists the id.
- **A pending rotation changes nothing.** The current issuer keeps full rights until the proposed issuer calls `accept_issuer`. Proposing again replaces the earlier proposal.
- **The issuer must be an account, not an `approval-vault`.** The vault can only move tokens, so it can't call `attest`. Use a Stellar multisig account.

### Example (Stellar CLI)

```bash
REPUTATION=$(jq -r .reputationRegistry deployments/testnet.json)
EVIDENCE=$(sha256sum on-time-report.json | cut -d' ' -f1)

# The issuer attests acme's On-Time Payer badge at level 2, valid for a year
stellar contract invoke --id $REPUTATION --source-account issuer --network testnet -- \
  attest --subject <G...acme> --badge on_time --level 2 \
  --expires_at $(( $(date +%s) + 365 * 86400 )) --evidence_hash $EVIDENCE

# Anyone can verify it
stellar contract invoke --id $REPUTATION --source-account anyone --network testnet --send=no -- \
  get --subject <G...acme> --badge on_time
```

### Deviations from the design proposal

- `NotIssuer` (1) is reserved and never returned. Writes call `require_auth()` on the stored issuer, so a wrong signer fails as a host auth error before contract code runs.
- `issuer_changed` has a single topic, `[issuer_changed]`, because there is no subject; both `old_issuer` and `new_issuer` are in the data map.
- `revoke` of an id the subject doesn't hold, including an unknown id, returns `BadgeNotFound` (5) rather than `UnknownBadge` (4).
- `TooManyBadges` (6) can't be reached while only four badge ids exist; the cap is enforced and unit-tested so it holds if more ids are added.

---

## 11. Contributing

This repo takes part in the **Stellar Wave** program on Drips: issues labelled `Stellar Wave` are open for contributors during each Wave. Full guide: [`CONTRIBUTING.md`](CONTRIBUTING.md), including what counts as a breaking change.

### First 30 minutes

1. Read this README, [`AGENTS.md`](AGENTS.md) and the [threat model](docs/threat-model.md).
2. Install Rust (the toolchain is pinned in `rust-toolchain.toml`) and run `./scripts/check.sh` until it passes. You don't need the Stellar CLI for tests.
3. Pick **one** issue from [`BACKLOG.md`](BACKLOG.md) (or a `good first issue` on GitHub) and comment on it before starting. [`ISSUES.md`](ISSUES.md) shows how earlier work, such as the `reputation-registry` (§10), was split into well-scoped items.

### Branches, commits and PRs

- **Branch names:** `feat/<issue>-short-name`, `fix/<issue>-short-name`, `test/…`, `docs/…`
- **Commits:** [Conventional Commits](https://www.conventionalcommits.org) — `feat(reputation-registry): add attest`
- **One issue per PR.** New contract code needs a test for every failure path, and `./scripts/check.sh` must pass. Fill in the PR template.
- Changing an event shape, function signature or error code is a **breaking change** ([Versioning](#versioning)) — call it out in the PR title.

## 12. Repository standards

✅ in place · ⬜ to add.

| Item | Status |
|---|---|
| CI: fmt, clippy, tests, Wasm size limit, coverage, `cargo audit` (`ci.yml`) | ✅ |
| Testnet deploy workflow that opens a PR with deployment records | ✅ |
| Release workflow publishing Wasm + `SHA256SUMS` | ✅ |
| Dependabot, issue templates, PR template | ✅ |
| `CONTRIBUTING.md`, `SECURITY.md`, `CHANGELOG.md`, threat model | ✅ |
| `LICENSE` file (Apache-2.0) | ✅ |
| `CODE_OF_CONDUCT.md` | ✅ |
| `CODEOWNERS` for `contracts/`, `.github/`, `scripts/deploy.sh` | ✅ |
| Merge guard: reject conflict markers (`scripts/check-conflict-markers.sh`, run by `check.sh`) | ✅ |
| `BACKLOG.md` (open) / `ISSUES.md` (done) | ✅ |

## License

Apache-2.0 — see [`LICENSE`](LICENSE).
