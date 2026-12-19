//! Storage access and TTL management for the dispute-window contract.
//!
//! # Storage tiers
//!
//! | Entry                 | Tier       | TTL policy                              |
//! |-----------------------|------------|-----------------------------------------|
//! | `DataKey::Config`     | instance   | always pinned to `max_ttl()`            |
//! | `DataKey::Claim(id)`  | persistent | extended to `CLAIM_TTL_LEDGERS` on each touch; bumped to `max_ttl()` for active windows (issue #417) |
//!
//! ## Why instance entries are pinned to max_ttl
//!
//! The config blob carries the admin, arbiter, and window lifecycle state.
//! Losing it to archival during an active dispute window would make the contract
//! permanently inoperable.  Pinning to `max_ttl()` on every mutating call is the
//! cheapest reliable guarantee.
//!
//! ## Persistent claim entries and archival resilience (issue #417)
//!
//! Claim records may need to remain readable for weeks after the window closes
//! (while settlements are processed and indexers replay state).  The contract
//! therefore:
//!
//! 1. **Extends on every touch** (`load_claim`, `save_claim`) so an actively
//!    disputed claim never expires during processing.
//! 2. **Extends generously at submission**, targeting at least
//!    `CLAIM_SETTLEMENT_BUFFER_SECONDS` beyond the window's deadline.
//! 3. **Provides a permissionless `extend_claim_ttl`** keeper path so any
//!    party — the claimant, an indexer, or a cron-style keeper — can top up a
//!    claim without the admin's cooperation (see `lib.rs`).
//!
//! The buffer is intentionally generous: a claim that expires before a claimant
//! can settle is a fund-access incident.

use soroban_sdk::Env;

use crate::error::DisputeError;
use crate::types::{Claim, DataKey, WindowConfig};

// ---------------------------------------------------------------------------
// TTL constants (issue #417)
// ---------------------------------------------------------------------------

/// Nominal Stellar ledger close time, in seconds.
///
/// Conservative (network can be slower), so ledger counts derived from
/// wall-clock durations always over-estimate, erring toward longer TTLs.
pub const SECONDS_PER_LEDGER: u64 = 5;

/// Buffer added on top of the window deadline when computing a claim's initial
/// TTL target: 90 days.  This covers the settlement phase that follows window
/// close and gives keepers a wide sweep window.
pub const CLAIM_SETTLEMENT_BUFFER_SECONDS: u64 = 90 * 24 * 60 * 60;

/// Floor for any persistent claim entry, regardless of remaining window
/// lifetime: roughly 30 days at nominal close time, with a 10% drift margin.
///
/// Computed as: ceil(30d * 1.1 / 5s) = ceil(2_851_200 / 5) = 570_241 ledgers.
pub const MIN_CLAIM_TTL_LEDGERS: u32 = {
    let buffer_seconds: u64 = 30 * 24 * 3600;
    let with_headroom = (buffer_seconds * 11 + 9) / 10;
    let ledgers = with_headroom / SECONDS_PER_LEDGER;
    if ledgers > u32::MAX as u64 {
        u32::MAX
    } else {
        ledgers as u32
    }
};

/// Threshold below which the instance entry is re-extended.  ~1 day.
pub const INSTANCE_LIFETIME_THRESHOLD: u32 = 17_280;
/// Amount added when the instance entry falls below threshold.  ~7 days.
pub const INSTANCE_BUMP_AMOUNT: u32 = 120_960;

// ---------------------------------------------------------------------------
// Helpers: instance TTL
// ---------------------------------------------------------------------------

/// Extend the instance entry.
///
/// Called on every mutating entry point.  Uses `max_ttl()` rather than a fixed
/// constant so protocol upgrades that raise the ceiling are automatically
/// honoured.
pub fn extend_instance(env: &Env) {
    let max_ttl = env.storage().max_ttl();
    env.storage().instance().extend_ttl(max_ttl, max_ttl);
}

// ---------------------------------------------------------------------------
// Helpers: config (instance storage)
// ---------------------------------------------------------------------------

/// Write the window configuration blob.
pub fn save_config(env: &Env, config: &WindowConfig) {
    env.storage().instance().set(&DataKey::Config, config);
    extend_instance(env);
}

/// Read the window configuration or return [`DisputeError::NotInitialized`].
pub fn load_config(env: &Env) -> Result<WindowConfig, DisputeError> {
    let cfg = env
        .storage()
        .instance()
        .get(&DataKey::Config)
        .ok_or(DisputeError::NotInitialized)?;
    extend_instance(env);
    Ok(cfg)
}

// ---------------------------------------------------------------------------
// Helpers: persistent claim entries (issue #417)
// ---------------------------------------------------------------------------

/// Convert a wall-clock duration in seconds to a ledger count, rounding up.
///
/// Ceiling ensures the resulting ledger count — when converted back to seconds —
/// is never less than the requested duration.  Saturates at `u32::MAX`.
pub fn seconds_to_ledgers(seconds: u64) -> u32 {
    let ledgers = seconds
        .saturating_add(SECONDS_PER_LEDGER - 1)
        .saturating_div(SECONDS_PER_LEDGER);
    ledgers.min(u32::MAX as u64) as u32
}

/// TTL target (ledgers) for a claim entry given the window's current deadline.
///
/// Targets the remaining time until `deadline` plus
/// `CLAIM_SETTLEMENT_BUFFER_SECONDS`, floored at `MIN_CLAIM_TTL_LEDGERS` and
/// clamped to the network's `max_entry_ttl`.
///
/// A claim submitted before the window opens targets the full deadline horizon.
/// After the window closes, the buffer alone keeps claims readable for the
/// settlement phase.
pub fn claim_ttl_target(env: &Env, deadline: u64) -> u32 {
    let now = env.ledger().timestamp();
    let remaining = deadline.saturating_sub(now);
    let with_buffer = remaining.saturating_add(CLAIM_SETTLEMENT_BUFFER_SECONDS);
    let ledgers = seconds_to_ledgers(with_buffer);
    let floored = ledgers.max(MIN_CLAIM_TTL_LEDGERS);
    floored.min(env.storage().max_ttl())
}

/// Write a claim entry and extend its TTL to the schedule-aware target.
pub fn save_claim(env: &Env, stream_id: u64, claim: &Claim, deadline: u64) {
    let key = DataKey::Claim(stream_id);
    env.storage().persistent().set(&key, claim);
    extend_claim(env, stream_id, deadline);
}

/// Load a claim and refresh its TTL.
///
/// Returns [`DisputeError::ClaimNotFound`] when the entry does not exist or
/// has been archived.
pub fn load_claim(env: &Env, stream_id: u64, deadline: u64) -> Result<Claim, DisputeError> {
    let key = DataKey::Claim(stream_id);
    let claim: Claim = env
        .storage()
        .persistent()
        .get(&key)
        .ok_or(DisputeError::ClaimNotFound)?;
    extend_claim(env, stream_id, deadline);
    Ok(claim)
}

/// Read a claim without changing its TTL.  Used by views and batch preflight.
pub fn peek_claim(env: &Env, stream_id: u64) -> Result<Claim, DisputeError> {
    env.storage()
        .persistent()
        .get(&DataKey::Claim(stream_id))
        .ok_or(DisputeError::ClaimNotFound)
}

/// Extend a claim entry to its schedule-aware TTL target.
///
/// This is the core of issue #417: every touch automatically renews the entry
/// so a claim cannot expire while actively being processed.
pub fn extend_claim(env: &Env, stream_id: u64, deadline: u64) {
    let target = claim_ttl_target(env, deadline);
    env.storage()
        .persistent()
        .extend_ttl(&DataKey::Claim(stream_id), target, target);
}

/// Extend a claim entry to the network's current `max_ttl`, regardless of the
/// deadline target.
///
/// Used by the permissionless `extend_claim_ttl` keeper path (issue #417).
/// If the entry is already at `max_ttl`, the host no-ops silently — the
/// contract does not need to guard against double-extension.
pub fn extend_claim_to_max(env: &Env, stream_id: u64) {
    let max_ttl = env.storage().max_ttl();
    env.storage()
        .persistent()
        .extend_ttl(&DataKey::Claim(stream_id), max_ttl, max_ttl);
}

/// True if a claim entry is currently present (not archived) in persistent storage.
pub fn claim_exists(env: &Env, stream_id: u64) -> bool {
    env.storage()
        .persistent()
        .has(&DataKey::Claim(stream_id))
}

// ---------------------------------------------------------------------------
// Unit tests (issue #612)
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;
    use soroban_sdk::testutils::Ledger;
    use soroban_sdk::{Address, Env};

    fn sample_config(env: &Env) -> WindowConfig {
        WindowConfig {
            admin: Address::generate(env),
            arbiter: Address::generate(env),
            window_seconds: 3_600,
            created_at: 1_000,
        }
    }

    // --- seconds_to_ledgers -------------------------------------------------

    #[test]
    fn seconds_to_ledgers_zero_is_zero() {
        assert_eq!(seconds_to_ledgers(0), 0);
    }

    #[test]
    fn seconds_to_ledgers_rounds_up() {
        assert_eq!(seconds_to_ledgers(1), 1);
        assert_eq!(seconds_to_ledgers(5), 1);
        assert_eq!(seconds_to_ledgers(6), 2);
        assert_eq!(seconds_to_ledgers(10), 2);
        assert_eq!(seconds_to_ledgers(11), 3);
    }

    #[test]
    fn seconds_to_ledgers_saturates_at_u32_max() {
        assert_eq!(seconds_to_ledgers(u64::MAX), u32::MAX);
        let just_over = (u32::MAX as u64) * SECONDS_PER_LEDGER + 1;
        assert_eq!(seconds_to_ledgers(just_over), u32::MAX);
    }

    #[test]
    fn seconds_to_ledgers_exact_boundary() {
        let exact = (u32::MAX as u64) * SECONDS_PER_LEDGER;
        assert_eq!(seconds_to_ledgers(exact), u32::MAX);
    }

    // --- extend_instance ----------------------------------------------------

    #[test]
    fn extend_instance_pins_instance_to_max_ttl() {
        let env = Env::default();
        env.storage().instance().set(&DataKey::Config, &sample_config(&env));
        extend_instance(&env);
        let ttl = env.storage().instance().get_ttl();
        assert_eq!(ttl, env.storage().max_ttl());
    }

    // --- save_config / load_config -----------------------------------------

    #[test]
    fn load_config_missing_returns_not_initialized() {
        let env = Env::default();
        let err = load_config(&env).unwrap_err();
        assert_eq!(err, DisputeError::NotInitialized);
    }

    #[test]
    fn save_then_load_config_round_trips() {
        let env = Env::default();
        let cfg = sample_config(&env);
        save_config(&env, &cfg);
        let loaded = load_config(&env).unwrap();
        assert_eq!(loaded.admin, cfg.admin);
        assert_eq!(loaded.arbiter, cfg.arbiter);
        assert_eq!(loaded.window_seconds, cfg.window_seconds);
        assert_eq!(loaded.created_at, cfg.created_at);
    }

    #[test]
    fn save_config_overwrites_previous_value() {
        let env = Env::default();
        let first = sample_config(&env);
        save_config(&env, &first);
        let mut second = sample_config(&env);
        second.window_seconds = 7_200;
        save_config(&env, &second);
        let loaded = load_config(&env).unwrap();
        assert_eq!(loaded.window_seconds, 7_200);
    }

    #[test]
    fn save_config_extends_instance_ttl() {
        let env = Env::default();
        let cfg = sample_config(&env);
        save_config(&env, &cfg);
        assert_eq!(env.storage().instance().get_ttl(), env.storage().max_ttl());
    }

    #[test]
    fn load_config_extends_instance_ttl() {
        let env = Env::default();
        let cfg = sample_config(&env);
        save_config(&env, &cfg);
        // Advance the ledger so the instance TTL is no longer at max.
        env.ledger().with_mut(|l| {
            l.sequence_number += 1;
        });
        let _ = load_config(&env).unwrap();
        assert_eq!(env.storage().instance().get_ttl(), env.storage().max_ttl());
    }

    // --- claim helpers (issue #417 surface) --------------------------------

    #[test]
    fn claim_ttl_target_floors_at_min() {
        let env = Env::default();
        env.ledger().with_mut(|l| {
            l.timestamp = 10_000;
        });
        // Deadline in the past: remaining is 0, buffer alone applies.
        let target = claim_ttl_target(&env, 0);
        assert!(target >= MIN_CLAIM_TTL_LEDGERS.min(env.storage().max_ttl()));
        assert!(target <= env.storage().max_ttl());
    }

    #[test]
    fn claim_ttl_target_clamps_to_max_ttl() {
        let env = Env::default();
        env.ledger().with_mut(|l| {
            l.timestamp = 0;
        });
        let target = claim_ttl_target(&env, u64::MAX);
        assert_eq!(target, env.storage().max_ttl());
    }

    #[test]
    fn load_claim_missing_returns_claim_not_found() {
        let env = Env::default();
        let err = load_claim(&env, 42, 1_000).unwrap_err();
        assert_eq!(err, DisputeError::ClaimNotFound);
    }

    #[test]
    fn peek_claim_missing_returns_claim_not_found() {
        let env = Env::default();
        let err = peek_claim(&env, 42).unwrap_err();
        assert_eq!(err, DisputeError::ClaimNotFound);
    }

    #[test]
    fn claim_exists_reflects_presence() {
        let env = Env::default();
        assert!(!claim_exists(&env, 7));
        let claim = Claim {
            stream_id: 7,
            claimant: Address::generate(&env),
            amount: 100,
            submitted_at: 0,
        };
        save_claim(&env, 7, &claim, 1_000);
        assert!(claim_exists(&env, 7));
    }
}
