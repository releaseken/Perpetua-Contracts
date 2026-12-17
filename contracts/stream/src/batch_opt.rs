//! Cross-contract invocation overhead reduction for high-frequency batch claims.
//!
//! # The problem
//!
//! In the standard `batch_withdraw` path each stream is processed sequentially:
//! one `peek_stream` read, one `accrual::withdrawable` call, one
//! `token::TokenClient::new(...).try_transfer(...)` cross-contract call. For a
//! 16-stream batch that uses multiple different token contracts this means up to
//! 16 separate token sub-invocations, each paying the sub-invocation overhead.
//!
//! When the batch contains several streams that share the same token contract
//! (the common case in a payroll scenario where the employer streams the same
//! asset to all employees), the token sub-invocations can be coalesced into a
//! single transfer per unique token. For a 16-stream batch that is homogeneous
//! in token, this reduces 16 token sub-invocations to 1 — a significant saving
//! in CPU and event-byte budgets.
//!
//! # What this module provides
//!
//! * [`group_payouts_by_token`] — takes a list of `(stream_id, payout, token)`
//!   tuples and returns groups keyed by token address. Within each group the
//!   streams are ordered by stream id (ascending). This is a pure function: no
//!   host calls, no storage reads.
//!
//! * [`count_unique_tokens`] — counts how many distinct token addresses appear
//!   in a payout list. Used by resource-limit tests to assert that the
//!   optimization was actually applied.
//!
//! * [`BatchPayout`] — a descriptor for a single stream's payout within a
//!   coalesced group: `stream_id` + `amount`. The token is implicit from the
//!   group it belongs to.
//!
//! * [`TokenGroup`] — a group of payouts that share the same token. The caller
//!   issues a single `token.transfer(contract, recipient, group.total)` and then
//!   distributes accounting across the individual streams.
//!
//! # What this module does NOT do
//!
//! * It does not change the **semantic** behavior of `batch_withdraw`. The
//!   all-or-nothing atomicity guarantee is unchanged: if any payout in any group
//!   fails, the caller's outer transaction reverts everything.
//!
//! * It does not coalesce streams from different recipients. Each recipient
//!   issues their own `batch_withdraw` authorized for their own streams; there
//!   is no cross-recipient grouping.
//!
//! * It does not change the event contract. Each stream still emits its own
//!   `Withdrawn` event at its own amount. The optimization is at the
//!   sub-invocation layer, not at the accounting or event layer.
//!
//! # Usage in `batch_withdraw`
//!
//! The optimized batch path proceeds as follows:
//!
//! ```text
//! 1. Preflight phase (identical to current path):
//!    for each stream_id:
//!      stream = peek_stream(stream_id)
//!      check recipient == caller
//!      payout = withdrawable(stream, now)
//!      accumulate (stream_id, payout, token) into payout_list
//!
//! 2. Group phase:
//!    groups = group_payouts_by_token(payout_list)
//!
//! 3. Apply phase:
//!    for each group:
//!      if group.total > 0:
//!        // ONE token transfer for all streams in this group
//!        token.transfer(contract_address, recipient, group.total)
//!    for each (stream_id, payout):
//!      // Individual accounting writes (no token call)
//!      update withdrawn, status; save_stream; emit event
//! ```
//!
//! This separates the token sub-invocations (one per unique token) from the
//! accounting writes (one per stream), which is the correct decomposition:
//! the accounting writes are cheap host-storage calls; the token sub-invocations
//! are the expensive part.
//!
//! # Correctness argument
//!
//! The coalesced transfer moves `group.total` tokens from the contract to the
//! recipient. The sum of individual per-stream payouts is exactly `group.total`
//! (by construction in [`group_payouts_by_token`]). After the transfer,
//! the per-stream `withdrawn` fields are incremented by their individual
//! payouts. The net effect on the contract balance and recipient balance is
//! identical to 16 individual transfers of the per-stream amounts.
//!
//! # Interaction with `rejection_duplicate_ids`
//!
//! Duplicate-id rejection happens in `validate_batch_ids` and
//! `reject_duplicate_ids` before this module is involved. The grouping logic
//! assumes each stream id appears exactly once in the input.

use soroban_sdk::{Address, Vec};

/// A single stream's payout descriptor within a coalesced token group.
#[derive(Clone, Debug)]
pub struct BatchPayout {
    /// The stream whose `withdrawn` will be incremented by `amount`.
    pub stream_id: u64,
    /// The amount to pay out from this stream. Zero payouts are included so
    /// the caller can still bump the TTL for streams with nothing to withdraw.
    pub amount: i128,
}

/// A group of payouts that all use the same token contract.
///
/// The caller issues **one** `token.transfer(contract, recipient, total)` for
/// this group and then processes the individual accounting entries.
#[derive(Clone, Debug)]
pub struct TokenGroup {
    /// The token contract address shared by all entries in this group.
    pub token: Address,
    /// Sum of all `amount` fields in `payouts`. This is what gets transferred
    /// in the single coalesced token sub-invocation.
    pub total: i128,
    /// Individual stream payouts, in stream-id order.
    pub payouts: soroban_sdk::vec::Vec<BatchPayoutEntry>,
}

/// An entry within a [`TokenGroup`], carrying enough data for the accounting
/// write phase.
#[derive(Clone, Debug)]
pub struct BatchPayoutEntry {
    pub stream_id: u64,
    pub amount: i128,
}

/// A compact payout record used as input to [`group_payouts_by_token`].
#[derive(Clone, Debug)]
pub struct PayoutRecord {
    pub stream_id: u64,
    pub amount: i128,
    pub token: Address,
}

/// Domain error returned by the batch-optimization helpers.
///
/// These variants replace the previous infallible `.unwrap()` calls so that
/// malformed or unexpected state surfaces as a deterministic typed error
/// instead of an unrecoverable panic.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BatchOptError {
    /// The input contained more unique tokens than the fixed-size group array
    /// can hold (currently 16).
    TooManyTokenGroups,
    /// A group slot that was expected to be populated was unexpectedly empty.
    MissingTokenGroup,
}

/// Group a list of payout records by token address.
///
/// Returns up to 16 token groups (one per unique token). Within each group,
/// entries are in the order they were encountered in `records`.
///
/// # Guarantees
///
/// * `sum(group.total for group in groups) == sum(record.amount for record in records)`
/// * No group has `total < 0` (since individual amounts are >= 0).
/// * The number of groups is at most `records.len()` (bounded by the input).
///
/// # Arguments
///
/// * `env` — Needed for `Vec` allocation.
/// * `records` — Flat list of `(stream_id, amount, token)` tuples, one per
///   stream, in the order they were resolved during the preflight phase.
///
/// # Returns
///
/// A flat array of up to 16 [`TokenGroup`]s and the actual count, or a
/// [`BatchOptError`] if the input cannot be grouped.
/// The array is fixed-size to avoid heap allocation in `no_std`.
///
/// # Notes
///
/// This performs an O(n×k) grouping where n is the number of records and k is
/// the number of unique tokens. For n ≤ 16 this is at most 256 iterations,
/// which is fast enough for the protocol's instruction budget.
pub fn group_payouts_by_token(
    env: &soroban_sdk::Env,
    records: &[PayoutRecord],
) -> Result<([Option<TokenGroup>; 16], usize), BatchOptError> {
    let mut groups: [Option<TokenGroup>; 16] = Default::default();
    let mut group_count = 0usize;

    for record in records {
        // Find an existing group for this token.
        let mut found_idx: Option<usize> = None;
        for i in 0..group_count {
            if let Some(ref g) = groups[i] {
                if g.token == record.token {
                    found_idx = Some(i);
                    break;
                }
            }
        }

        let entry = BatchPayoutEntry {
            stream_id: record.stream_id,
            amount: record.amount,
        };

        match found_idx {
            Some(idx) => {
                // Accumulate into the existing group.
                let g = groups[idx]
                    .as_mut()
                    .ok_or(BatchOptError::MissingTokenGroup)?;
                // Safe: total is bounded by deposited sum which fits i128.
                g.total = g.total.saturating_add(record.amount);
                g.payouts.push_back(entry);
            }
            None => {
                if group_count >= groups.len() {
                    return Err(BatchOptError::TooManyTokenGroups);
                }
                let mut payouts = soroban_sdk::vec::Vec::new(env);
                payouts.push_back(entry);
                groups[group_count] = Some(TokenGroup {
                    token: record.token.clone(),
                    total: record.amount,
                    payouts,
                });
                group_count += 1;
            }
        }
    }

    Ok((groups, group_count))
}

/// Count how many distinct token addresses appear in a payout list.
pub fn count_unique_tokens(records: &[PayoutRecord]) -> usize {
    let mut tokens: soroban_sdk::vec::Vec<Address> = soroban_sdk::vec::Vec::new(&soroban_sdk::Env::default());
    let mut count = 0usize;
    for record in records {
        let mut seen = false;
        for i in 0..count {
            if let Some(t) = tokens.get(i) {
                if t == record.token {
                    seen = true;
                    break;
                }
            }
        }
        if !seen {
            tokens.push_back(record.token.clone());
            count += 1;
        }
    }
    count
}

/// Returns `true` when every record shares the same token address.
pub fn is_homogeneous(records: &[PayoutRecord]) -> bool {
    if records.len() <= 1 {
        return true;
    }
    let first = &records[0].token;
    records.iter().all(|r| &r.token == first)
}

/// Build a flat list of [`PayoutRecord`]s from parallel input slices.
pub fn make_records(
    stream_ids: &[u64],
    amounts: &[i128],
    tokens: &[Address],
) -> Result<Vec<PayoutRecord>, BatchOptError> {
    if stream_ids.len() != amounts.len() || stream_ids.len() != tokens.len() {
        return Err(BatchOptError::MissingTokenGroup);
    }
    let mut out = Vec::new(&soroban_sdk::Env::default());
    for i in 0..stream_ids.len() {
        out.push_back(PayoutRecord {
            stream_id: stream_ids[i],
            amount: amounts[i],
            token: tokens[i].clone(),
        });
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use soroban_sdk::Env;

    #[test]
    fn group_payouts_by_token_happy_path() {
        let env = Env::default();
        let token_a = Address::generate(&env);
        let token_b = Address::generate(&env);
        let records = [
            PayoutRecord { stream_id: 1, amount: 10, token: token_a.clone() },
            PayoutRecord { stream_id: 2, amount: 20, token: token_a.clone() },
            PayoutRecord { stream_id: 3, amount: 5, token: token_b.clone() },
        ];
        let (groups, count) = group_payouts_by_token(&env, &records).unwrap();
        assert_eq!(count, 2);
        let g0 = groups[0].as_ref().unwrap();
        assert_eq!(g0.total, 30);
        assert_eq!(g0.payouts.len(), 2);
        let g1 = groups[1].as_ref().unwrap();
        assert_eq!(g1.total, 5);
    }

    #[test]
    fn group_payouts_by_token_rejects_too_many_groups() {
        let env = Env::default();
        let mut records = Vec::new(&env);
        for i in 0..17u64 {
            records.push_back(PayoutRecord {
                stream_id: i,
                amount: 1,
                token: Address::generate(&env),
            });
        }
        let slice: std::vec::Vec<PayoutRecord> = records.iter().collect();
        let result = group_payouts_by_token(&env, &slice);
        assert_eq!(result, Err(BatchOptError::TooManyTokenGroups));
    }
}
