//! Storage access and TTL management for the event-sink contract.
//!
//! # Storage tiers
//!
//! | Key | Tier | TTL strategy |
//! |-----|------|-------------|
//! | `Config` | instance | always pinned to `max_ttl()` |
//! | `PendingAdmin` | instance | same instance TTL, cleared on accept/rotate |
//! | `EntryCount` | instance | same instance TTL |
//! | `Emitter(addr)` — allow-list flag | persistent | `MIN_ENTRY_TTL_LEDGERS` |
//!
//! No per-entry persistent storage: entries are emitted as ledger events only,
//! keeping the on-chain footprint constant regardless of throughput.

use soroban_sdk::{Address, Env};

use crate::error::SinkError;
use crate::types::{DataKey, SinkConfig};

/// Nominal Stellar ledger close time in seconds.
pub const SECONDS_PER_LEDGER: u64 = 5;

/// 30-day buffer for persistent allow-list entries.
const TTL_BUFFER_SECONDS: u64 = 30 * 24 * 60 * 60;

/// Minimum floor TTL for persistent entries (~30 days + 10 % drift margin).
pub const MIN_ENTRY_TTL_LEDGERS: u32 = {
    let with_headroom = TTL_BUFFER_SECONDS * 11 / 10;
    let ledgers = with_headroom.div_ceil(SECONDS_PER_LEDGER);
    if ledgers > u32::MAX as u64 {
        u32::MAX
    } else {
        ledgers as u32
    }
};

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

/// Load the config or return [`SinkError::NotInitialized`].
pub fn load_config(env: &Env) -> Result<SinkConfig, SinkError> {
    let config = env
        .storage()
        .instance()
        .get(&DataKey::Config)
        .ok_or(SinkError::NotInitialized)?;
    extend_instance(env);
    Ok(config)
}

/// Write the config and bump the instance TTL.
pub fn save_config(env: &Env, config: &SinkConfig) {
    env.storage().instance().set(&DataKey::Config, config);
    extend_instance(env);
}

// ---------------------------------------------------------------------------
// Entry counter
// ---------------------------------------------------------------------------

/// Read the current entry count (defaults to `0` on a fresh contract).
pub fn entry_count(env: &Env) -> u64 {
    env.storage()
        .instance()
        .get(&DataKey::EntryCount)
        .unwrap_or(0)
}

/// Atomically read the current count and increment it, returning the value
/// *before* the increment (i.e. the ID assigned to the new entry).
///
/// # Errors
///
/// Returns [`SinkError::EntryCountOverflow`] if the counter is at `u64::MAX`.
pub fn allocate_entry_id(env: &Env) -> Result<u64, SinkError> {
    let current = entry_count(env);
    let next = current
        .checked_add(1)
        .ok_or(SinkError::EntryCountOverflow)?;
    env.storage().instance().set(&DataKey::EntryCount, &next);
    extend_instance(env);
    Ok(current)
}

// ---------------------------------------------------------------------------
// Emitter allow-list (persistent storage)
// ---------------------------------------------------------------------------

/// Storage key for a registered emitter address.
///
/// We use a free-standing `contracttype` enum variant that wraps an `Address`
/// so each emitter occupies its own persistent ledger entry, avoiding an
/// unbounded `Map` deserialization cost.
fn emitter_key(emitter: &Address) -> soroban_sdk::Val {
    // We store a boolean flag under a composite key built from a fixed prefix
    // symbol and the address, encoded as a tuple.  Using the raw Val approach
    // keeps compatibility with the `has` / `get` / `set` / `remove` API without
    // requiring an extra contracttype.
    use soroban_sdk::{IntoVal, Symbol};
    (Symbol::new(emitter.env(), "emitter"), emitter.clone()).into_val(emitter.env())
}

/// Return `true` if `emitter` is on the allow-list.
pub fn is_registered_emitter(env: &Env, emitter: &Address) -> bool {
    env.storage()
        .persistent()
        .get::<_, bool>(&emitter_key(emitter))
        .unwrap_or(false)
}

/// Add `emitter` to the allow-list.
pub fn register_emitter(env: &Env, emitter: &Address) {
    let key = emitter_key(emitter);
    env.storage().persistent().set(&key, &true);
    env.storage().persistent().extend_ttl(
        &key,
        MIN_ENTRY_TTL_LEDGERS,
        MIN_ENTRY_TTL_LEDGERS.min(env.storage().max_ttl()),
    );
}

/// Remove `emitter` from the allow-list.
pub fn deregister_emitter(env: &Env, emitter: &Address) {
    env.storage().persistent().remove(&emitter_key(emitter));
}

// ---------------------------------------------------------------------------
// Re-entrancy guard (issue #460)
// ---------------------------------------------------------------------------

/// Return `true` if the `Executing` flag is currently set, indicating that
/// another `emit` or `batch_emit` call is in progress on this ledger.
pub fn is_executing(env: &Env) -> bool {
    env.storage()
        .instance()
        .get::<_, bool>(&DataKey::Executing)
        .unwrap_or(false)
}

/// Set the `Executing` flag to `true`.  Called at the start of every mutating
/// dispatch before any other state is read or written.
pub fn set_executing(env: &Env) {
    env.storage().instance().set(&DataKey::Executing, &true);
}

/// Clear the `Executing` flag.  Called at the end of every mutating dispatch,
/// whether the call succeeded or failed (via the `?` operator on the inner
/// result), so the flag is never left set across ledger boundaries.
pub fn clear_executing(env: &Env) {
    env.storage().instance().remove(&DataKey::Executing);
}

// ---------------------------------------------------------------------------
// Zero-address / forbidden-admin guards
// ---------------------------------------------------------------------------

/// Return `true` if `addr` is the all-zeros Stellar account (`G…WHF`), which
/// cannot sign and therefore must never become admin.
pub fn is_zero_address(env: &Env, addr: &Address) -> bool {
    use soroban_sdk::String;
    let zero = Address::from_string(&String::from_str(
        env,
        "GAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAWHF",
    ));
    *addr == zero
}

/// Return `true` for any address that must never be installed as admin.
pub fn is_forbidden_admin(env: &Env, addr: &Address) -> bool {
    is_zero_address(env, addr) || *addr == env.current_contract_address()
}

#[cfg(test)]
mod tests {
    use super::*;
    use soroban_sdk::testutils::Address as _;
    use soroban_sdk::Env;

    fn sample_config(env: &Env) -> SinkConfig {
        SinkConfig {
            admin: Address::generate(env),
            max_batch_size: 10,
            paused: false,
        }
    }

    #[test]
    fn extend_instance_pins_ttl_to_max() {
        let env = Env::default();
        extend_instance(&env);
        let max_ttl = env.storage().max_ttl();
        assert_eq!(env.storage().instance().get_ttl(), max_ttl);
    }

    #[test]
    fn load_config_returns_not_initialized_when_absent() {
        let env = Env::default();
        let err = load_config(&env).unwrap_err();
        assert_eq!(err, SinkError::NotInitialized);
    }

    #[test]
    fn save_and_load_config_round_trip() {
        let env = Env::default();
        let config = sample_config(&env);
        save_config(&env, &config);
        let loaded = load_config(&env).unwrap();
        assert_eq!(loaded, config);
    }

    #[test]
    fn save_config_overwrites_previous_value() {
        let env = Env::default();
        let first = sample_config(&env);
        save_config(&env, &first);
        let mut second = sample_config(&env);
        second.max_batch_size = 42;
        save_config(&env, &second);
        assert_eq!(load_config(&env).unwrap(), second);
    }

    #[test]
    fn entry_count_defaults_to_zero() {
        let env = Env::default();
        assert_eq!(entry_count(&env), 0);
    }

    #[test]
    fn allocate_entry_id_increments_and_returns_previous() {
        let env = Env::default();
        assert_eq!(allocate_entry_id(&env).unwrap(), 0);
        assert_eq!(entry_count(&env), 1);
        assert_eq!(allocate_entry_id(&env).unwrap(), 1);
        assert_eq!(entry_count(&env), 2);
    }

    #[test]
    fn allocate_entry_id_overflow_returns_error_and_preserves_count() {
        let env = Env::default();
        env.storage().instance().set(&DataKey::EntryCount, &u64::MAX);
        let err = allocate_entry_id(&env).unwrap_err();
        assert_eq!(err, SinkError::EntryCountOverflow);
        assert_eq!(entry_count(&env), u64::MAX);
    }

    #[test]
    fn emitter_registration_lifecycle() {
        let env = Env::default();
        let emitter = Address::generate(&env);
        assert!(!is_registered_emitter(&env, &emitter));
        register_emitter(&env, &emitter);
        assert!(is_registered_emitter(&env, &emitter));
        deregister_emitter(&env, &emitter);
        assert!(!is_registered_emitter(&env, &emitter));
    }

    #[test]
    fn executing_flag_set_and_clear() {
        let env = Env::default();
        assert!(!is_executing(&env));
        set_executing(&env);
        assert!(is_executing(&env));
        clear_executing(&env);
        assert!(!is_executing(&env));
    }

    #[test]
    fn zero_and_forbidden_admin_guards() {
        let env = Env::default();
        let zero = Address::from_string(&soroban_sdk::String::from_str(
            &env,
            "GAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAWHF",
        ));
        assert!(is_zero_address(&env, &zero));
        assert!(is_forbidden_admin(&env, &zero));
        let other = Address::generate(&env);
        assert!(!is_zero_address(&env, &other));
        assert!(!is_forbidden_admin(&env, &other));
        let contract = env.current_contract_address();
        assert!(is_forbidden_admin(&env, &contract));
    }
}
