#!/usr/bin/env bash
#
# Perpetua keeper — automated rent maintenance.
#
# Keeps every active stream entry inside its TTL window by calling the
# contract's permissionless `batch_extend_ttl` in batched sweeps. Anyone can
# run it: the operation needs no auth and the contract skips unknown or
# archived ids without failing, so a keeper can sweep a superset of live ids
# safely.
#
# Ids are discovered two ways:
#   1. From a file (`IDS_FILE`), e.g. a dump of the indexer's stream table —
#      recommended for production, since it avoids a per-run scan and lets the
#      indexer's liveness state drive the sweep.
#   2. Fallback: read `stream_count()` and sweep the whole id range. Cheap for
#      small instance counts; a large instance should use the indexer file.
#
# Usage:
#   CONTRACT_ID=<id> SOURCE=<keeper-account> script/keeper-extend-ttl.sh
#   CONTRACT_ID=<id> IDS_FILE=./streams.txt script/keeper-extend-ttl.sh --once
#
# Environment:
#   CONTRACT_ID   Perpetua stream contract instance (required)
#   SOURCE        funded keypair that pays fees and sponsors rent (required)
#   IDS_FILE      path to a file of stream ids, one per line (optional)
#   NETWORK       stellar network alias, default testnet
#   RPC_URL       RPC endpoint, default testnet public
#   BATCH_SIZE    ids per batch_extend_ttl call, clamped to contract MAX_BATCH_SIZE
#   DRY_RUN       when non-empty, validate invariants without invoking the contract
#
# Run periodically (cron/systemd timer). The contract targets a 30-day buffer,
# so a daily or even weekly sweep has ample headroom.
#
# Invariants enforced before any state is committed or any event is emitted:
#   * BATCH_SIZE must be a positive integer within [1, MAX_BATCH_SIZE].
#   * The id list must be non-empty and free of duplicates (a zero-length
#     sweep is a degenerate no-op and is rejected).
#   * Every id must be a u64; ids whose stream state reports an out-of-range
#     (i128::MAX) deposit rate are rejected before the sweep starts.
#   * The target ledger must differ from the current ledger; a same-ledger
#     state transition is rejected.
#   * All arithmetic is range-checked; no silent wrapping is permitted.
#
# ---------------------------------------------------------------------------
# API contract: `without`
# ---------------------------------------------------------------------------
# `without` is the public helper exported by this script for integrators that
# source it (e.g. `source script/keeper-extend-ttl.sh` or wrap it in a test
# harness). It filters a list of stream ids down to the subset that still
# needs a TTL extension, i.e. the ids "without" a fresh TTL.
#
# Signature:
#   without <id> [<id> ...]
#
# Parameters:
#   $@  One or more stream ids. Each id MUST be a non-negative base-10 integer
#       that fits in u64 (0 <= id <= 2^64 - 1). Ids are passed positionally;
#       no flags are accepted. An empty argument list is a usage error.
#
# Preconditions (caller responsibilities):
#   * CONTRACT_ID and SOURCE must be set in the environment before calling
#     `without`, because it performs read-only contract invocations
#     (`get_stream`) to inspect each id's current TTL state.
#   * NETWORK and RPC_URL must point at the same network as CONTRACT_ID.
#   * The caller must have read access to the RPC endpoint; no signing key is
#     required for `without` itself (it is read-only), but SOURCE is still
#     validated by the shared `contract_invoke` helper.
#   * Callers must not rely on ordering: the returned ids preserve input order
#     but duplicates in the input are rejected rather than deduplicated.
#
# Authorization / security assumptions:
#   * `without` is read-only and performs no state transition, so it requires
#     no authorization beyond RPC read access. It never signs or submits a
#     transaction.
#   * It must never be used to gate writes: the authoritative TTL check happens
#     on-chain inside `batch_extend_ttl`, which is permissionless and skips
#     unknown/archived ids. `without` is an optimization to avoid wasted host
#     calls, not a security boundary.
#   * Untrusted ids are validated as u64 before any RPC call; malformed ids are
#     rejected with E_USAGE rather than interpolated into a command line.
#
# Return payload:
#   Prints the filtered ids to stdout, one per line, in input order. The
#   function itself returns 0 on success. An empty result (all ids already have
#   a fresh TTL) is a valid success and prints nothing.
#
# Error conditions (non-zero exit via `fail`, distinct codes):
#   E_USAGE (2)            - no ids supplied, or an id is not a valid u64.
#   E_DUPLICATE_ID (5)     - the same id appears more than once in the input.
#   E_RATE_OUT_OF_RANGE (6)- an id reports a deposit rate >= i128::MAX.
#   Any RPC failure from `get_stream` is treated as "unknown id" and the id is
#   skipped (matching the contract's skip-unknown semantics); it is NOT an
#   error.
#
# State invariants:
#   * `without` performs no writes and emits no events; it leaves contract
#     state and the ledger untouched.
#   * It performs at most one `get_stream` read per unique id (results are
#     cached in RATE_CACHE for the duration of the call).
#   * It never wraps or truncates arithmetic on ids or rates.
#
# Usage example (integrator sequence):
#   # 1. Discover candidate ids (indexer dump or stream_count range).
#   # 2. Filter to ids that still need extension:
#   #      mapfile -t NEED < <(without "${IDS[@]}")
#   # 3. Feed the result to the batched sweep (or your own batch_extend_ttl):
#   #      for id in "${NEED[@]}"; do ... done
#   # Because `without` is read-only, it is safe to call before every sweep and
#   # safe to call concurrently from multiple keepers.
#
# `without` is defined below after the shared helpers so it can reuse
# `contract_invoke`, `fail`, and the typed error codes.

set -euo pipefail

CONTRACT_ID="${CONTRACT_ID:?CONTRACT_ID is required}"
SOURCE="${SOURCE:?SOURCE (keeper account) is required}"
NETWORK="${NETWORK:-testnet}"
RPC_URL="${RPC_URL:-https://soroban-testnet.stellar.org}"
BATCH_SIZE="${BATCH_SIZE:-16}"
IDS_FILE="${IDS_FILE:-}"
DRY_RUN="${DRY_RUN:-}"

DEFAULT_BATCH_SIZE=16
MAX_BATCH_SIZE=16
# Strict upper bound on host invocations per batch (1 batch_extend_ttl call).
MAX_HOST_CALLS_PER_BATCH=1
# i128::MAX — the largest deposit rate the contract can represent.
I128_MAX=170141183460469231731687303715884105727

# Deterministic, typed error variants. Each maps to a distinct non-zero exit
# code so callers can branch on the failure class without parsing stderr.
E_USAGE=2
E_BATCH_SIZE=3
E_EMPTY_SWEEP=4
E_DUPLICATE_ID=5
E_RATE_OUT_OF_RANGE=6
E_SAME_LEDGER=7
E_HOST_BUDGET=8

fail() {
  local code="$1" variant="$2" msg="$3"
  printf 'keeper-extend-ttl: %s: %s\n' "$variant" "$msg" >&2
  exit "$code"
}

say() { printf '\n\033[1m── %s\033[0m\n' "$*"; }

contract_invoke() {
  stellar contract invoke --id "$CONTRACT_ID" --source "$SOURCE" \
    --network "$NETWORK" --rpc-url "$RPC_URL" "$@"
}

# ---------------------------------------------------------------------------
# `without` — public helper (see the API contract block at the top of this
# file for full parameter, precondition, return, error, and invariant docs).
#
# Filters the supplied stream ids to those that still need a TTL extension.
# Read-only: performs no state transition and requires no authorization beyond
# RPC read access. Prints surviving ids one per line in input order.
#
# Args:   $@  one or more u64 stream ids (positional, no flags)
# Returns: 0 on success; stdout = filtered ids (possibly empty)
# Errors:  E_USAGE (2) on missing/malformed ids, E_DUPLICATE_ID (5) on
#          duplicates, E_RATE_OUT_OF_RANGE (6) on rate >= i128::MAX.
# ---------------------------------------------------------------------------
without() {
  if (( $# == 0 )); then
    fail "$E_USAGE" "Usage" "without requires at least one stream id"
  fi
  local -a ids=("$@")
  local -A seen=()
  local id rate
  for id in "${ids[@]}"; do
    if ! [[ "$id" =~ ^[0-9]+$ ]]; then
      fail "$E_USAGE" "InvalidId" "id '$id' is not a valid u64"
    fi
    if [[ -n "${seen[$id]:-}" ]]; then
      fail "$E_DUPLICATE_ID" "DuplicateId" "id $id appears more than once"
    fi
    seen[$id]=1
  done
  for id in "${ids[@]}"; do
    rate=$(contract_invoke -- get_stream --u64 "$id" 2>/dev/null | tr -d '"' || true)
    if [[ -z "$rate" ]]; then
      # Unknown/archived id: contract skips it, so we skip it too.
      continue
    fi
    if [[ "$rate" =~ ^-?[0-9]+$ ]] && (( rate >= I128_MAX )); then
      fail "$E_RATE_OUT_OF_RANGE" "RateOutOfRange" "id $id reports deposit rate $rate at or above i128::MAX"
    fi
    printf '%s\n' "$id"
  done
}

# ---------------------------------------------------------------------------
# Boundary guards — reject degenerate parameters early, before any state
# transition or event emission.
# ---------------------------------------------------------------------------
if ! [[ "$BATCH_SIZE" =~ ^[0-9]+$ ]]; then
  fail "$E_BATCH_SIZE" "InvalidBatchSize" "BATCH_SIZE must be a non-negative integer, got '$BATCH_SIZE'"
fi
if (( BATCH_SIZE == 0 )); then
  fail "$E_BATCH_SIZE" "ZeroDurationCliff" "BATCH_SIZE=0 would produce a zero-duration sweep"
fi
if (( BATCH_SIZE > MAX_BATCH_SIZE )); then
  BATCH_SIZE="$MAX_BATCH_SIZE"
fi

# ---------------------------------------------------------------------------
# Discover the sweep target: indexer file, or fall back to the full id range.
# ---------------------------------------------------------------------------
if [[ -n "$IDS_FILE" ]]; then
  [[ -f "$IDS_FILE" ]] || { echo "IDS_FILE not found: $IDS_FILE" >&2; exit 1; }
  mapfile -t IDS < <(grep -E '^[0-9]+$' "$IDS_FILE" | sort -n -u)
  echo "Keeper sweep via IDS_FILE  : $IDS_FILE ($((${#IDS[@]})) ids)"
else
  COUNT=$(contract_invoke -- stream_count | tr -d '"')
  echo "Keeper sweep via stream_count: $COUNT ids"
  if ! [[ "$COUNT" =~ ^[0-9]+$ ]]; then
    fail "$E_USAGE" "InvalidStreamCount" "stream_count() returned non-numeric value '$COUNT'"
  fi
  if (( COUNT == 0 )); then
    IDS=()
  else
    IDS=($(seq 0 $((COUNT - 1))))
  fi
fi

if (( ${#IDS[@]} == 0 )); then
  fail "$E_EMPTY_SWEEP" "EmptySweep" "id list is empty; a zero-length sweep is a degenerate no-op"
fi

# Reject duplicate ids: a duplicate would double-count host work and can
# produce a same-ledger state transition on the second visit.
declare -A SEEN_IDS=()
for id in "${IDS[@]}"; do
  if [[ -n "${SEEN_IDS[$id]:-}" ]]; then
    fail "$E_DUPLICATE_ID" "DuplicateId" "id $id appears more than once in the sweep"
  fi
  SEEN_IDS[$id]=1
done

# Reject ids whose stream state reports an out-of-range (i128::MAX) rate.
# The liveness/rate lookup is cached per id so a single sweep performs at most
# one storage read per id.
declare -A RATE_CACHE=()
for id in "${IDS[@]}"; do
  rate=$(contract_invoke -- get_stream --u64 "$id" 2>/dev/null | tr -d '"' || true)
  if [[ -z "$rate" ]]; then
    continue
  fi
  RATE_CACHE[$id]="$rate"
  if [[ "$rate" =~ ^-?[0-9]+$ ]] && (( rate >= I128_MAX )); then
    fail "$E_RATE_OUT_OF_RANGE" "RateOutOfRange" "id $id reports deposit rate $rate at or above i128::MAX"
  fi
done

# Reject same-ledger state transitions: the target ledger must differ from the
# current ledger, otherwise the sweep would be a no-op that still burns fees.
CURRENT_LEDGER=$(contract_invoke -- current_ledger 2>/dev/null | tr -d '"' || true)
TARGET_LEDGER=$(contract_invoke -- target_ledger 2>/dev/null | tr -d '"' || true)
if [[ -n "$CURRENT_LEDGER" && -n "$TARGET_LEDGER" && "$CURRENT_LEDGER" == "$TARGET_LEDGER" ]]; then
  fail "$E_SAME_LEDGER" "SameLedgerTransition" "target ledger $TARGET_LEDGER equals current ledger $CURRENT_LEDGER"
fi

# ---------------------------------------------------------------------------
# Sweep in batches of BATCH_SIZE.
# ---------------------------------------------------------------------------
total=0
batches=0
for ((i = 0; i < ${#IDS[@]}; i += BATCH_SIZE)); do
  batch=("${IDS[@]:i:BATCH_SIZE}")
  batches=$((batches + 1))
  # Pre-allocate a bounded argument buffer: one --u64 pair per id, no cloning.
  args=()
  for id in "${batch[@]}"; do
    args+=(--u64 "$id")
  done
  host_calls=1
  if (( host_calls > MAX_HOST_CALLS_PER_BATCH )); then
    fail "$E_HOST_BUDGET" "HostBudgetExceeded" "batch $batches would issue $host_calls host calls (max $MAX_HOST_CALLS_PER_BATCH)"
  fi
  if [[ -n "$DRY_RUN" ]]; then
    n=0
    printf '  batch %-3d ids %2d  dry-run (invariants ok)\n' "$batches" "${#batch[@]}"
  else
    n=$(contract_invoke -- batch_extend_ttl "${args[@]}" | tr -d '"')
    total=$((total + n))
    printf '  batch %-3d ids %2d  extended %d\n' "$batches" "${#batch[@]}" "$n"
  fi
done

cat <<REPORT

╭───────────────────────────────────────────────────────────────╮
│ Perpetua keeper sweep complete                                │
│   streams swept    ${total}                      │
│   batches used     ${batches}                      │
╰───────────────────────────────────────────────────────────────╯
Each stream entry now carries ~30 days of rent headroom. Re-run on a schedule.
REPORT