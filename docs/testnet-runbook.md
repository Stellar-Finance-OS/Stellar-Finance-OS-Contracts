# Testnet runbook

A start-to-finish walkthrough: deploy all three contracts to testnet, then exercise
every main flow by hand. It takes about 15 minutes with the Stellar CLI installed.

> Testnet resets periodically. After a reset, redeploy and merge the new
> `deployments/testnet.json`.

## 0. Identities

Create and fund a few testnet accounts. These live in the CLI's local config
and must **never** be committed.

```bash
for who in deployer alice bob carol acme client issuer; do
  stellar keys generate $who --network testnet --fund
done
```

## 1. Deploy

Either run **Actions → Deploy (testnet)** with approvers
`["$(stellar keys address alice)","$(stellar keys address bob)","$(stellar keys address carol)"]`,
threshold `2` and reputation issuer `$(stellar keys address issuer)`, then
merge the PR it opens. Or deploy locally:

```bash
STELLAR_ACCOUNT=deployer \
VAULT_APPROVERS="[\"$(stellar keys address alice)\",\"$(stellar keys address bob)\",\"$(stellar keys address carol)\"]" \
VAULT_THRESHOLD=2 \
REPUTATION_ISSUER="$(stellar keys address issuer)" \
./scripts/deploy.sh testnet
```

Then confirm the policy:

```bash
stellar contract invoke --id approval-vault --source-account alice --network testnet --send=no -- get_policy
```

## 2. A test token

Use the native XLM asset contract, so no issuer setup is needed:

```bash
TOKEN=$(stellar contract id asset --asset native --network testnet)
```

## 3. Vault: deposit → propose → approve → execute

```bash
VAULT=approval-vault
INV() { stellar contract invoke --id "$1" --source-account "$2" --network testnet -- "${@:3}"; }

# acme deposits 100 XLM (7 decimals)
INV $VAULT acme deposit --from acme --token $TOKEN --amount 1000000000
INV $VAULT acme balance --token $TOKEN

# alice proposes paying client 10 XLM, valid for one hour
MEMO=$(printf 'payment-request-1' | sha256sum | cut -d' ' -f1)
INV $VAULT alice propose --proposer alice --token $TOKEN --to client \
  --amount 100000000 --memo_ref $MEMO --expires_at $(( $(date +%s) + 3600 ))
# → prints the proposal id, e.g. 0

INV $VAULT alice execute --id 0      # expected: Error(Contract, #10) ThresholdNotMet
INV $VAULT bob approve --approver bob --id 0
INV $VAULT carol execute --id 0      # succeeds, client receives 10 XLM
INV $VAULT carol get_proposal --id 0 # status: Executed
```

Failure checks worth doing by hand:

| Try | Expected |
|---|---|
| `client` calls `propose` | `#3 NotApprover` |
| `bob` approves proposal 0 twice | `#7 AlreadyApproved` |
| propose with `--expires_at` in the past | `#9 InvalidExpiry` |
| propose more than the vault holds, approve, execute | `#13 InsufficientBalance` |
| propose with `--token` set to an account address | `#14 InvalidToken` |

## 4. Vault: change the approver set

```bash
INV $VAULT alice propose_policy_update --proposer alice \
  --new_approvers "[\"$(stellar keys address alice)\",\"$(stellar keys address bob)\"]" \
  --new_threshold 2 --expires_at $(( $(date +%s) + 3600 ))
INV $VAULT bob approve_policy_update --approver bob --id 1
INV $VAULT bob update_policy --id 1
INV $VAULT bob get_policy            # carol is gone; threshold 2
```

## 5. Invoices: register → partial pay → pay → (void)

```bash
REG=invoice-registry
ID=$(printf 'invoice-0001:%s' "$INVOICE_ID_SALT" | sha256sum | cut -d' ' -f1)
DOC=$(printf 'invoice-0001-pdf-bytes' | sha256sum | cut -d' ' -f1)

INV $REG acme register --business acme --id $ID --token $TOKEN --amount 50000000 --content_hash $DOC --payee acme
INV $REG client pay --payer client --business acme --id $ID --amount 20000000
INV $REG client get --business acme --id $ID         # paid 20000000, status Open
INV $REG client pay --payer client --business acme --id $ID --amount 40000000   # #5 Overpayment
INV $REG client pay --payer client --business acme --id $ID --amount 30000000   # status Paid
INV $REG acme void --business acme --id $ID                      # #4 NotOpen
```

## 6. Reputation: attest → get → revoke → rotate the issuer

```bash
REP=reputation-registry
EVIDENCE=$(printf 'on-time-report-2026-11' | sha256sum | cut -d' ' -f1)
YEAR=$(( $(date +%s) + 365 * 86400 ))

INV $REP issuer attest --subject acme --badge on_time --level 2 --expires_at $YEAR --evidence_hash $EVIDENCE
INV $REP client get --subject acme --badge on_time       # level 2, expired false
INV $REP client badges --subject acme                    # ["on_time"]
INV $REP issuer attest --subject acme --badge on_time --level 4 --expires_at $YEAR --evidence_hash $EVIDENCE  # #2 InvalidLevel
INV $REP issuer attest --subject acme --badge vip --level 1 --expires_at $YEAR --evidence_hash $EVIDENCE      # #4 UnknownBadge
INV $REP acme attest --subject acme --badge books --level 3 --expires_at $YEAR --evidence_hash $EVIDENCE      # auth failure: acme isn't the issuer
INV $REP issuer revoke --subject acme --badge on_time
INV $REP client get --subject acme --badge on_time       # null
INV $REP issuer revoke --subject acme --badge on_time    # #5 BadgeNotFound

# Two-step issuer rotation: nothing changes until the new issuer accepts.
INV $REP issuer propose_issuer --new_issuer alice
INV $REP bob accept_issuer --new_issuer bob              # #7 NoPendingIssuer
INV $REP alice accept_issuer --new_issuer alice
INV $REP client issuer                                   # alice
```

## 7. Check events

```bash
stellar events --network testnet --start-ledger <ledger from step 1> \
  --id $(jq -r .invoiceRegistry deployments/testnet.json)
```

You should see `registered`, two `paid` events (`total_paid` 20000000, then
50000000), with topics matching [`docs/events.md`](events.md).

For the reputation registry, use `--id $(jq -r .reputationRegistry deployments/testnet.json)`.
You should see `attested`, `revoked` (both with `acme`'s address as topic 1)
and one `issuer_changed` with only the event name as topic.

## 8. Clean up

Nothing to clean up on-chain. Testnet resets on its own. Keep the
`stellar keys` identities out of git; `.gitignore` already excludes `.stellar/`.
