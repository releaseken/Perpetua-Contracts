//! Storage access and TTL management for the cliff-vesting contract.
//!
//! # Storage tiers
//!
//! | Key | Tier | TTL strategy |
//! |-----|------|-------------|
//! | `Config` | instance | always pinned to `max_ttl()` |
//! | `PendingAdmin` | instance | same instance TTL, cleared on rotation |
//! | `NextScheduleId` | instance | same instance TTL |
//! | `Schedule(id)` | persistent | remaining lifetime + 30-day buffer, floor |
//!
//! # Ordering guarantee
//!
//! `NextScheduleId` must never expire before the schedules it issued.  Because
//! the instance entry is always pinned to the network maximum and persistent
//! entries are bounded by `max_entry_ttl`, this invariant holds automatically.

use soroban_sdk::{Address, Env};

use crate::error::Error;
use crate::types::{DataKey, VestingConfig, VestingSchedule};

/// Nominal Stellar ledger close time in seconds.
pub const SECONDS_PER_LEDGER: u64 = 5;

/// 30-day buffer added to a schedule's remaining lifetime when targeting TTL.
pub const TTL_BUFFER_SECONDS: u64 = 30 * 24 * 60 * 60;

/// Minimum floor TTL for a schedule entry (~30 days + 10% drift margin).
pub const MIN_SCHEDULE_TTL_LEDGERS: u32 = 570_240;

// ---------------------------------------------------------------------------
// Helpers
// ---------------------------------------------------------------------------

/// Ceiling division: `ceil(seconds / SECONDS_PER_LEDGER)`.
///
/// Returns `Error::Overflow` if the ledger count does not fit in `u32`.
pub fn seconds_to_ledgers(seconds: u64) -> Result<u32, Error> {
    let whole_ledgers = seconds / SECONDS_PER_LEDGER;
    let ledgers = whole_ledgers
        .checked_add(if seconds % SECONDS_PER_LEDGER == 0 {
            0
        } else {
            1
        })
        .ok_or(Error::Overflow)?;
    u32::try_from(ledgers).map_err(|_| Error::Overflow)
}

/// Network's current maximum entry TTL.
pub fn max_entry_ttl(env: &Env) -> u32 {
    env.storage().max_ttl()
}

// ---------------------------------------------------------------------------
// Instance TTL
// ---------------------------------------------------------------------------

/// Pin the instance entry to the network maximum.
pub fn extend_instance(env: &Env) {
    let max_ttl = env.storage().max_ttl();
    env.storage().instance().extend_ttl(max_ttl, max_ttl);
}

// ---------------------------------------------------------------------------
// Config helpers
// ---------------------------------------------------------------------------

/// Load the config or return `NotInitialized`.
pub fn load_config(env: &Env) -> Result<VestingConfig, Error> {
    let config = env
        .storage()
        .instance()
        .get(&DataKey::Config)
        .ok_or(Error::NotInitialized)?;
    extend_instance(env);
    Ok(config)
}

/// Write the config and bump the instance TTL.
pub fn save_config(env: &Env, config: &VestingConfig) {
    env.storage().instance().set(&DataKey::Config, config);
    extend_instance(env);
}

// ---------------------------------------------------------------------------
// Schedule ID counter
// ---------------------------------------------------------------------------

/// Read the next schedule ID (defaults to 0 on a fresh contract).
pub fn next_schedule_id(env: &Env) -> u64 {
    env.storage()
        .instance()
        .get(&DataKey::NextScheduleId)
        .unwrap_or(0)
}

/// Allocate the next schedule ID, checking for `u64` overflow.
pub fn allocate_schedule_id(env: &Env) -> Result<u64, Error> {
    let current = next_schedule_id(env);
    let next = current
        .checked_add(1)
        .ok_or(Error::ScheduleIdOverflow)?;
    env.storage()
        .instance()
        .set(&DataKey::NextScheduleId, &next);
    extend_instance(env);
    Ok(current)
}

/// Number of issued schedule IDs (== `NextScheduleId`).
pub fn schedule_count(env: &Env) -> u64 {
    next_schedule_id(env)
}

// ---------------------------------------------------------------------------
// Schedule persistence
// ---------------------------------------------------------------------------

/// How many ledgers to keep a schedule entry alive at `now`.
pub fn ttl_target_ledgers(env: &Env, schedule: &VestingSchedule) -> Result<u32, Error> {
    let now = env.ledger().timestamp();

    // Account for in-progress pause: the effective end slides forward.
    let effective_end = schedule
        .end_time
        .saturating_add(schedule.paused_total)
        .saturating_add(match schedule.paused_at {
            Some(paused_at) => now.saturating_sub(paused_at),
            None => 0,
        });

    let remaining = effective_end.saturating_sub(now);
    let target = seconds_to_ledgers(remaining.saturating_add(TTL_BUFFER_SECONDS))?;
    let floored = target.max(MIN_SCHEDULE_TTL_LEDGERS);
    Ok(floored.min(max_entry_ttl(env)))
}

/// Read a schedule for a mutating call, extending its TTL.
pub fn load_schedule(env: &Env, schedule_id: u64) -> Result<VestingSchedule, Error> {
    let key = DataKey::Schedule(schedule_id);
    let schedule = env
        .storage()
        .persistent()
        .get(&key)
        .ok_or(Error::ScheduleNotFound)?;
    extend_schedule(env, schedule_id, &schedule)?;
    Ok(schedule)
}

/// Read a schedule without extending its TTL (views and batch preflight).
///
/// Issue #404: `peek_schedule` is used throughout the batch deserialization
/// path so that each schedule is deserialized at most once per batch call.
/// Once loaded, all subsequent per-item computations operate on the already-
/// deserialized `VestingSchedule` value with no additional storage round-trips.
pub fn peek_schedule(env: &Env, schedule_id: u64) -> Result<VestingSchedule, Error> {
    env.storage()
        .persistent()
        .get(&DataKey::Schedule(schedule_id))
        .ok_or(Error::ScheduleNotFound)
}

/// Write a schedule and extend its TTL.
pub fn save_schedule(env: &Env, schedule_id: u64, schedule: &VestingSchedule) -> Result<(), Error> {
    let key = DataKey::Schedule(schedule_id);
    env.storage().persistent().set(&key, schedule);
    extend_schedule(env, schedule_id, schedule)
}

/// Extend a schedule's persistent TTL.
pub fn extend_schedule(
    env: &Env,
    schedule_id: u64,
    schedule: &VestingSchedule,
) -> Result<(), Error> {
    let target = ttl_target_ledgers(env, schedule)?;
    env.storage().persistent().extend_ttl(
        &DataKey::Schedule(schedule_id),
        target,
        target,
    );
    Ok(())
}

/// Return `true` if the persistent entry for `schedule_id` exists.
pub fn schedule_exists(env: &Env, schedule_id: u64) -> bool {
    env.storage()
        .persistent()
        .has(&DataKey::Schedule(schedule_id))
}

// ---------------------------------------------------------------------------
// Zero-address / forbidden-admin guards
// ---------------------------------------------------------------------------

pub fn is_zero_address(env: &Env, addr: &Address) -> bool {
    use soroban_sdk::String;
    let zero = Address::from_string(&String::from_str(
        env,
        "GAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAWHF",
    ));
    *addr == zero
}

pub fn is_forbidden_admin(env: &Env, addr: &Address) -> bool {
    is_zero_address(env, addr) || *addr == env.current_contract_address()
}

#[cfg(test)]
mod tests {
    use super::*;
    use soroban_sdk::testutils::Ledger;
    use soroban_sdk::{Address, Env};

    fn make_config(env: &Env) -> VestingConfig {
        VestingConfig {
            admin: Address::generate(env),
            token: Address::generate(env),
            min_vesting_duration: 0,
            max_vesting_duration: 0,
            paused: false,
        }
    }

    // -----------------------------------------------------------------------
    // seconds_to_ledgers
    // -----------------------------------------------------------------------

    #[test]
    fn seconds_to_ledgers_zero_is_zero() {
        assert_eq!(seconds_to_ledgers(0), Ok(0));
    }

    #[test]
    fn seconds_to_ledgers_rounds_up() {
        assert_eq!(seconds_to_ledgers(1), Ok(1));
        assert_eq!(seconds_to_ledgers(5), Ok(1));
        assert_eq!(seconds_to_ledgers(6), Ok(2));
        assert_eq!(seconds_to_ledgers(10), Ok(2));
        assert_eq!(seconds_to_ledgers(11), Ok(3));
    }

    #[test]
    fn seconds_to_ledgers_checks_u32_boundary() {
        let exact = u64::from(u32::MAX) * SECONDS_PER_LEDGER;
        assert_eq!(seconds_to_ledgers(exact), Ok(u32::MAX));

        let over = exact + 1;
        assert_eq!(seconds_to_ledgers(over), Err(Error::Overflow));
        assert_eq!(
            seconds_to_ledgers(u64::try_from(i64::MAX).unwrap()),
            Err(Error::Overflow)
        );
        assert_eq!(seconds_to_ledgers(u64::MAX), Err(Error::Overflow));
    }

    // -----------------------------------------------------------------------
    // max_entry_ttl / extend_instance
    // -----------------------------------------------------------------------

    #[test]
    fn max_entry_ttl_matches_env() {
        let env = Env::default();
        assert_eq!(max_entry_ttl(&env), env.storage().max_ttl());
    }

    #[test]
    fn extend_instance_pins_instance_ttl_to_max() {
        let env = Env::default();
        env.storage().instance().set(&DataKey::NextScheduleId, &0u64);
        extend_instance(&env);
        let ttl = env.storage().instance().get_ttl();
        assert_eq!(ttl, env.storage().max_ttl());
    }

    // -----------------------------------------------------------------------
    // load_config / save_config
    // -----------------------------------------------------------------------

    #[test]
    fn load_config_missing_returns_not_initialized() {
        let env = Env::default();
        let err = load_config(&env).unwrap_err();
        assert_eq!(err, Error::NotInitialized);
    }

    #[test]
    fn save_then_load_config_roundtrips() {
        let env = Env::default();
        let config = make_config(&env);
        save_config(&env, &config);
        let loaded = load_config(&env).unwrap();
        assert_eq!(loaded.admin, config.admin);
        assert_eq!(loaded.token, config.token);
        assert_eq!(loaded.min_vesting_duration, config.min_vesting_duration);
        assert_eq!(loaded.max_vesting_duration, config.max_vesting_duration);
        assert_eq!(loaded.paused, config.paused);
    }

    #[test]
    fn load_config_extends_instance_ttl() {
        let env = Env::default();
        let config = make_config(&env);
        save_config(&env, &config);
        // Advance the ledger so the instance TTL is no longer at max.
        env.ledger().with_mut(|l| {
            l.sequence_number += 10;
        });
        let _ = load_config(&env).unwrap();
        assert_eq!(env.storage().instance().get_ttl(), env.storage().max_ttl());
    }
}
