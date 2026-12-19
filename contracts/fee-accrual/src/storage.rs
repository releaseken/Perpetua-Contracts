//! Storage access and automated entry lifetime (TTL) extension for the `fee-accrual` contract.
//!
//! # Storage tiers & archival resilience (issue #390)
//!
//! | Key | Tier | TTL strategy |
//! |-----|------|--------------|
//! | `Config` | instance | always pinned to `max_ttl()` on every mutation |
//! | `PendingAdmin` | instance | shares instance TTL, cleared on rotation |
//! | `TotalProtocolFees` | instance | shares instance TTL, pinned to `max_ttl()` on update |
//! | `TotalKeeperFees` | instance | shares instance TTL, pinned to `max_ttl()` on update |
//! | `StreamFee(stream_id)` | persistent | extended to `MIN_ENTRY_TTL_LEDGERS` (~30 days + 10% drift margin) on writes and via permissionless keeper sweeps |

use soroban_sdk::{Address, Env};

use crate::error::FeeError;
use crate::types::{DataKey, FeeConfig, StreamFeeRecord};

/// Nominal Stellar ledger close time in seconds.
pub const SECONDS_PER_LEDGER: u64 = 5;

/// 30-day buffer in seconds for persistent stream fee records.
pub const TTL_BUFFER_SECONDS: u64 = 30 * 24 * 60 * 60;

/// Minimum TTL floor for persistent entries, in ledgers.
/// Approximately 30 days at the nominal 5-second close time, with a 10%
/// headroom multiplier to absorb ledger-close drift (570,240 ledgers).
pub const MIN_ENTRY_TTL_LEDGERS: u32 = {
    let with_headroom = TTL_BUFFER_SECONDS * 11 / 10;
    let ledgers = with_headroom.div_ceil(SECONDS_PER_LEDGER);
    if ledgers > u32::MAX as u64 {
        u32::MAX
    } else {
        ledgers as u32
    }
};

/// TTL threshold below which a persistent entry bump is triggered.
pub const ENTRY_LIFETIME_THRESHOLD: u32 = MIN_ENTRY_TTL_LEDGERS;

/// Legacy constant alias for the persistent bump target.
pub const BUMP_LEDGERS_PERSISTENT: u32 = MIN_ENTRY_TTL_LEDGERS;
/// Legacy constant alias for the persistent bump threshold.
pub const MIN_TTL_LEDGERS_PERSISTENT: u32 = ENTRY_LIFETIME_THRESHOLD;

/// Convert a wall-clock duration in seconds to a ledger count, rounding up.
///
/// Issue #597: short-circuit on zero input and avoid the saturating add when
/// the value already fits, keeping the arithmetic identical while removing
/// redundant work on the common hot path.
pub fn seconds_to_ledgers(seconds: u64) -> u32 {
    if seconds == 0 {
        return 0;
    }
    // `seconds + (SECONDS_PER_LEDGER - 1)` can only overflow near u64::MAX;
    // in that case the result saturates to u32::MAX regardless, so we can
    // short-circuit before doing the division.
    let max_seconds_for_u32 = (u32::MAX as u64) * SECONDS_PER_LEDGER;
    if seconds > max_seconds_for_u32 {
        return u32::MAX;
    }
    let ledgers = (seconds + (SECONDS_PER_LEDGER - 1)) / SECONDS_PER_LEDGER;
    if ledgers > u32::MAX as u64 {
        u32::MAX
    } else {
        ledgers as u32
    }
}

/// Effective persistent TTL target clamped to the network's `max_ttl()`.
pub fn target_entry_ttl(env: &Env) -> u32 {
    MIN_ENTRY_TTL_LEDGERS.min(env.storage().max_ttl())
}

/// Pin the instance storage entry to the network maximum TTL.
pub fn extend_instance(env: &Env) {
    let max_ttl = env.storage().max_ttl();
    env.storage().instance().extend_ttl(max_ttl, max_ttl);
}

/// Extend the persistent TTL for `DataKey::StreamFee(stream_id)` to the target floor.
/// Returns the target ledger horizon applied.
pub fn extend_stream_fee_ttl(env: &Env, stream_id: u64) -> u32 {
    let target = target_entry_ttl(env);
    let threshold = ENTRY_LIFETIME_THRESHOLD.min(target);
    env.storage().persistent().extend_ttl(
        &DataKey::StreamFee(stream_id),
        threshold,
        target,
    );
    target
}

/// Extend a persistent stream fee entry directly to the network's `max_ttl()`.
pub fn extend_stream_fee_to_max(env: &Env, stream_id: u64) -> u32 {
    let max_ttl = env.storage().max_ttl();
    env.storage()
        .persistent()
        .extend_ttl(&DataKey::StreamFee(stream_id), max_ttl, max_ttl);
    max_ttl
}

/// Return `true` if a persistent fee record exists for `stream_id`.
pub fn has_stream_fee(env: &Env, stream_id: u64) -> bool {
    env.storage()
        .persistent()
        .has(&DataKey::StreamFee(stream_id))
}

/// Load the configuration from instance storage and automatically refresh instance TTL.
pub fn load_config(env: &Env) -> Result<FeeConfig, FeeError> {
    let config: FeeConfig = env
        .storage()
        .instance()
        .get(&DataKey::Config)
        .ok_or(FeeError::NotInitialized)?;
    extend_instance(env);
    Ok(config)
}

/// Read the configuration without mutating TTL (for pure read-only queries).
pub fn peek_config(env: &Env) -> Result<FeeConfig, FeeError> {
    env.storage()
        .instance()
        .get(&DataKey::Config)
        .ok_or(FeeError::NotInitialized)
}

/// Save configuration to instance storage and pin instance TTL to `max_ttl()`.
pub fn save_config(env: &Env, config: &FeeConfig) {
    env.storage().instance().set(&DataKey::Config, config);
    extend_instance(env);
}

/// Read a stream fee record without bumping its TTL (used in views and batch pre-flight).
pub fn peek_stream_fee(env: &Env, stream_id: u64) -> Option<StreamFeeRecord> {
    env.storage()
        .persistent()
        .get(&DataKey::StreamFee(stream_id))
}

/// Read a stream fee record without changing its TTL.
pub fn get_stream_fee(env: &Env, stream_id: u64) -> Option<StreamFeeRecord> {
    env.storage()
        .persistent()
        .get(&DataKey::StreamFee(stream_id))
}

/// Check whether a persistent fee record exists for `stream_id`.
pub fn stream_fee_exists(env: &Env, stream_id: u64) -> bool {
    env.storage()
        .persistent()
        .has(&DataKey::StreamFee(stream_id))
}

pub fn set_stream_fee(env: &Env, record: &StreamFeeRecord) {
    let key = DataKey::StreamFee(record.stream_id);
    env.storage().persistent().set(&key, record);
    extend_stream_fee_ttl(env, record.stream_id);
}

pub fn get_total_protocol_fees(env: &Env) -> i128 {
    env.storage()
        .instance()
        .get(&DataKey::TotalProtocolFees)
        .unwrap_or(0)
}

pub fn set_total_protocol_fees(env: &Env, amount: i128) {
    env.storage()
        .instance()
        .set(&DataKey::TotalProtocolFees, &amount);
    extend_instance(env);
}

/// Set total protocol fees in instance storage without triggering an immediate
/// `extend_instance` call. Used inside coalesced batch writes where
/// `extend_instance` is invoked once at the end of the batch (Issue #391).
pub fn set_total_protocol_fees_no_bump(env: &Env, amount: i128) {
    env.storage()
        .instance()
        .set(&DataKey::TotalProtocolFees, &amount);
}

pub fn get_total_keeper_fees(env: &Env) -> i128 {
    env.storage()
        .instance()
        .get(&DataKey::TotalKeeperFees)
        .unwrap_or(0)
}

pub fn set_total_keeper_fees(env: &Env, amount: i128) {
    env.storage()
        .instance()
        .set(&DataKey::TotalKeeperFees, &amount);
    extend_instance(env);
}

/// Set total keeper fees in instance storage without triggering an immediate
/// `extend_instance` call. Used inside coalesced batch writes where
/// `extend_instance` is invoked once at the end of the batch (Issue #391).
pub fn set_total_keeper_fees_no_bump(env: &Env, amount: i128) {
    env.storage()
        .instance()
        .set(&DataKey::TotalKeeperFees, &amount);
}

pub fn set_pending_admin(env: &Env, nominee: &Address) {
    env.storage()
        .instance()
        .set(&DataKey::PendingAdmin, nominee);
    extend_instance(env);
}

pub fn get_pending_admin(env: &Env) -> Option<Address> {
    env.storage().instance().get(&DataKey::PendingAdmin)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn seconds_to_ledgers_preserves_rounding_and_saturation() {
        // Zero short-circuit.
        assert_eq!(seconds_to_ledgers(0), 0);
        // Exact multiples.
        assert_eq!(seconds_to_ledgers(5), 1);
        assert_eq!(seconds_to_ledgers(10), 2);
        // Rounding up.
        assert_eq!(seconds_to_ledgers(1), 1);
        assert_eq!(seconds_to_ledgers(6), 2);
        // Saturation at u32::MAX.
        assert_eq!(seconds_to_ledgers(u64::MAX), u32::MAX);
        assert_eq!(seconds_to_ledgers((u32::MAX as u64) * SECONDS_PER_LEDGER), u32::MAX);
        assert_eq!(
            seconds_to_ledgers((u32::MAX as u64) * SECONDS_PER_LEDGER + 1),
            u32::MAX
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use soroban_sdk::testutils::Ledger as _;

    #[test]
    fn stream_fee_write_refreshes_ttl_after_ledger_advancement() {
        let env = Env::default();
        let contract_id = env.register(crate::FeeAccrual, ());
        let record = StreamFeeRecord {
            stream_id: 1,
            total_processed: 10_000,
            protocol_fee_accrued: 80,
            keeper_fee_accrued: 20,
            protocol_fee_claimed: 0,
            keeper_fee_claimed: 0,
            is_settled: false,
        };

        env.as_contract(&contract_id, || set_stream_fee(&env, &record));
        let initial_ttl = env.as_contract(&contract_id, || {
            env.storage()
                .persistent()
                .get_ttl(&DataKey::StreamFee(record.stream_id))
        });
        let sequence = env.ledger().sequence();
        env.ledger().set_sequence_number(sequence + 100_000);
        env.as_contract(&contract_id, || {
            assert!(peek_stream_fee(&env, record.stream_id).is_some());
        });
        let ttl_after_read = env.as_contract(&contract_id, || {
            env.storage()
                .persistent()
                .get_ttl(&DataKey::StreamFee(record.stream_id))
        });
        assert_eq!(ttl_after_read, initial_ttl - 100_000);

        env.as_contract(&contract_id, || {
            set_stream_fee(&env, &record);
            set_total_protocol_fees(&env, 80);
        });

        let expected_entry_ttl =
            env.as_contract(&contract_id, || target_entry_ttl(&env));
        let expected_instance_ttl =
            env.as_contract(&contract_id, || env.storage().max_ttl());
        let persistent_ttl = env.as_contract(&contract_id, || {
            env.storage()
                .persistent()
                .get_ttl(&DataKey::StreamFee(record.stream_id))
        });
        let instance_ttl =
            env.as_contract(&contract_id, || env.storage().instance().get_ttl());

        assert_eq!(persistent_ttl, expected_entry_ttl);
        assert_eq!(instance_ttl, expected_instance_ttl);
    }
}
