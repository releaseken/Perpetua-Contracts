#![no_std]
//! # Perpetua event-sink
//!
//! A structured, permissioned audit-log sink for the Perpetua protocol.
//!
//! ## Purpose
//!
//! Protocol contracts (stream, cliff-vesting, pause-clock, …) call `emit` to
//! deposit typed [`SinkEntry`] records here.  The sink validates each entry,
//! assigns a globally-monotonic `entry_id`, and emits a structured
//! [`events::EntryAccepted`] ledger event.  Client tooling (indexers, SDKs,
//! dashboards) subscribes to this single contract instead of monitoring every
//! protocol contract individually.
//!
//! ## Issue #461 — modular error types with custom messages
//!
//! All failure modes are expressed as variants of [`SinkError`], organised
//! into four semantic groups (Initialization, Authorization, Payload
//! validation, Arithmetic/limits).  Each variant carries a `const fn message()`
//! so TypeScript/Python SDKs that decode a `u32` discriminant from the ledger
//! can surface the canonical human-readable description without embedding Rust
//! docs.  A `group()` helper allows coarse client-side branching on error
//! category.
//!
//! ## Authorization model
//!
//! | operation | who may call |
//! |-----------|-------------|
//! | `init` | admin (signs the call) |
//! | `emit`, `batch_emit` | registered emitter contracts only |
//! | `register_emitter`, `deregister_emitter` | admin |
//! | `set_accepting` | admin |
//! | `set_admin`, `propose_admin`, `accept_admin` | admin |
//! | `get_config`, `entry_count` | permissionless |
//!
//! ## Footprint
//!
//! Entries are **not stored on-chain**; they are emitted as ledger events only.
//! The on-chain footprint is constant: one instance entry (`Config` +
//! `EntryCount` + optional `PendingAdmin`) plus one persistent entry per
//! registered emitter.

#[cfg(all(target_family = "wasm", not(target_os = "none")))]
compile_error!(
    "Perpetua production WASM must be built for wasm32v1-none; \
     wasm32-unknown-unknown can emit unsupported features."
);
#[cfg(all(target_family = "wasm", debug_assertions))]
compile_error!("Perpetua production WASM must be built without debug assertions; use --release.");
#[cfg(all(target_family = "wasm", feature = "testutils"))]
compile_error!("Perpetua production WASM must not enable the testutils feature.");

#[cfg(test)]
extern crate std;

mod error;
mod events;
mod storage;
mod types;

pub use error::SinkError;
pub use types::{DataKey, SinkConfig, SinkEntry};

use soroban_sdk::{contract, contractimpl, Address, Env, Symbol, Vec};

/// Maximum byte length of a `SinkEntry` payload.
///
/// Bounded by the ledger event data budget and the instruction cost of
/// serialising large byte strings.  At 512 bytes, a payload comfortably holds
/// any reasonable structured log record while staying well inside protocol
/// limits.
pub const MAX_PAYLOAD_BYTES: u32 = 512;

/// Maximum number of entries a single `batch_emit` call may submit.
pub const MAX_BATCH_SIZE: u32 = 16;

// ---------------------------------------------------------------------------
// Contract
// ---------------------------------------------------------------------------

#[contract]
pub struct EventSink;

#[contractimpl]
impl EventSink {
    // -----------------------------------------------------------------------
    // Initialization
    // -----------------------------------------------------------------------

    /// Initialize the event-sink with an admin address.
    ///
    /// The sink starts with `accepting = true` so the first registered emitter
    /// can call `emit` immediately after registration.
    ///
    /// # Errors
    ///
    /// * [`SinkError::AlreadyInitialized`] — `init` has already been called.
    /// * [`SinkError::InvalidNewAdmin`] — `admin` is the zero address or this contract.
    pub fn init(env: Env, admin: Address) -> Result<(), SinkError> {
        if storage::is_forbidden_admin(&env, &admin) {
            return Err(SinkError::InvalidNewAdmin);
        }
        if env.storage().instance().has(&DataKey::Config) {
            return Err(SinkError::AlreadyInitialized);
        }
        admin.require_auth();
        let config = SinkConfig {
            admin,
            accepting: true,
        };
        storage::save_config(&env, &config);
        Ok(())
    }

    // -----------------------------------------------------------------------
    // Emit — registered emitters only
    // -----------------------------------------------------------------------

    /// Validate and accept a single structured audit-log entry.
    ///
    /// Returns the globally-monotonic `entry_id` assigned to this entry.
    ///
    /// # Re-entrancy protection (issue #460)
    ///
    /// An `Executing` instance flag is set before any state is mutated and
    /// cleared unconditionally on return.  A concurrent or re-entrant
    /// invocation that finds the flag set returns [`SinkError::ReentrancyGuard`]
    /// immediately.
    ///
    /// # Invariant assertion (issue #460)
    ///
    /// After the counter is incremented the post-condition
    /// `new_count == entry_id + 1` is checked.  Failure returns
    /// [`SinkError::InvariantViolation`] and reverts the call.
    ///
    /// # Validation (issue #461 — custom error messages per failure mode)
    ///
    /// Entry structure is validated before authentication or storage access.
    ///
    /// | Check | Error on failure |
    /// |-------|-----------------|
    /// | Sink is `accepting` | [`SinkError::Unauthorized`] |
    /// | Caller is a registered emitter | [`SinkError::CallerNotRegisteredEmitter`] |
    /// | `entry.topic` is non-empty | [`SinkError::EmptyTopic`] |
    /// | `entry.source_contract` is non-zero | [`SinkError::InvalidSourceContract`] |
    /// | `entry.sequence > 0` | [`SinkError::InvalidSequence`] |
    /// | `entry.payload.len() ≤ MAX_PAYLOAD_BYTES` | [`SinkError::PayloadTooLarge`] |
    ///
    /// # Errors
    ///
    /// * Any of the validation errors listed above.
    /// * [`SinkError::ReentrancyGuard`] — concurrent re-entrant call detected.
    /// * [`SinkError::EntryCountOverflow`] — the entry counter reached `u64::MAX`.
    /// * [`SinkError::InvariantViolation`] — post-condition counter check failed.
    pub fn emit(env: Env, caller: Address, entry: SinkEntry) -> Result<u64, SinkError> {
        Self::validate_entry(&env, &entry)?;
        caller.require_auth();

        // Re-entrancy gate: fail immediately if another emit is in progress.
        if storage::is_executing(&env) {
            return Err(SinkError::ReentrancyGuard);
        }
        storage::set_executing(&env);

        let result = Self::emit_inner(&env, &caller, entry);

        // Always clear the guard, whether the inner call succeeded or not.
        storage::clear_executing(&env);
        result
    }

    fn emit_inner(env: &Env, caller: &Address, entry: SinkEntry) -> Result<u64, SinkError> {
        Self::validate_entry(env, &entry)?;
        let config = storage::load_config(env)?;

        if !config.accepting {
            return Err(SinkError::Unauthorized);
        }
        if !storage::is_registered_emitter(env, caller) {
            return Err(SinkError::CallerNotRegisteredEmitter);
        }

        // CEI: allocate ID and write counter before emitting the event.
        let count_before = storage::entry_count(env);
        let entry_id = storage::allocate_entry_id(env)?;
        let count_after = storage::entry_count(env);
        let expected_count = count_before
            .checked_add(1)
            .ok_or(SinkError::EntryCountOverflow)?;
        let expected_next_id = entry_id
            .checked_add(1)
            .ok_or(SinkError::InvariantViolation)?;

        // Invariant: counter must have advanced by exactly 1.
        if count_after != expected_count || count_after != expected_next_id {
            return Err(SinkError::InvariantViolation);
        }

        events::entry_accepted(
            env,
            entry_id,
            entry.source_contract,
            entry.topic,
            entry.sequence,
            entry.payload,
        );
        Ok(entry_id)
    }

    /// Validate and accept multiple entries in a single invocation.
    ///
    /// All entries are validated before any IDs are allocated; a single
    /// invalid entry reverts the entire batch.  Returns the fir

/* … truncated 12454 chars — edit only what you need near the top … */

#[cfg(test)]
mod types_tests {
    use super::*;
    use soroban_sdk::{testutils::Address as _, Bytes, Env, Symbol};

    fn sample_entry(env: &Env) -> SinkEntry {
        SinkEntry {
            source_contract: Address::generate(env),
            topic: Symbol::new(env, "transfer"),
            sequence: 1,
            payload: Bytes::from_slice(env, b"hello"),
        }
    }

    #[test]
    fn data_key_variants_are_distinct() {
        assert_ne!(DataKey::Config, DataKey::EntryCount);
        assert_ne!(DataKey::Config, DataKey::Executing);
        assert_ne!(DataKey::EntryCount, DataKey::Executing);
        assert_ne!(DataKey::Config, DataKey::PendingAdmin);
        assert_ne!(DataKey::EntryCount, DataKey::PendingAdmin);
        assert_ne!(DataKey::Executing, DataKey::PendingAdmin);
    }

    #[test]
    fn data_key_emitter_variant_compares_by_address() {
        let env = Env::default();
        let a = Address::generate(&env);
        let b = Address::generate(&env);
        assert_eq!(DataKey::Emitter(a.clone()), DataKey::Emitter(a.clone()));
        assert_ne!(DataKey::Emitter(a.clone()), DataKey::Emitter(b));
        assert_ne!(DataKey::Emitter(a), DataKey::Config);
    }

    #[test]
    fn sink_config_round_trips_through_storage() {
        let env = Env::default();
        let admin = Address::generate(&env);
        let config = SinkConfig {
            admin: admin.clone(),
            accepting: true,
        };
        storage::save_config(&env, &config);
        let loaded = storage::load_config(&env).expect("config should load");
        assert_eq!(loaded.admin, admin);
        assert!(loaded.accepting);
    }

    #[test]
    fn sink_config_accepting_false_is_preserved() {
        let env = Env::default();
        let admin = Address::generate(&env);
        let config = SinkConfig {
            admin: admin.clone(),
            accepting: false,
        };
        storage::save_config(&env, &config);
        let loaded = storage::load_config(&env).expect("config should load");
        assert_eq!(loaded.admin, admin);
        assert!(!loaded.accepting);
    }

    #[test]
    fn load_config_returns_not_initialized_when_absent() {
        let env = Env::default();
        assert_eq!(
            storage::load_config(&env),
            Err(SinkError::NotInitialized)
        );
    }

    #[test]
    fn sink_entry_fields_are_preserved() {
        let env = Env::default();
        let entry = sample_entry(&env);
        assert_eq!(entry.topic, Symbol::new(&env, "transfer"));
        assert_eq!(entry.sequence, 1);
        assert_eq!(entry.payload.len(), 5);
    }

    #[test]
    fn sink_entry_accepts_empty_payload() {
        let env = Env::default();
        let entry = SinkEntry {
            source_contract: Address::generate(&env),
            topic: Symbol::new(&env, "ping"),
            sequence: 1,
            payload: Bytes::new(&env),
        };
        assert_eq!(entry.payload.len(), 0);
    }

    #[test]
    fn sink_entry_payload_at_max_boundary() {
        let env = Env::default();
        let payload = Bytes::from_slice(&env, &[0u8; MAX_PAYLOAD_BYTES as usize]);
        let entry = SinkEntry {
            source_contract: Address::generate(&env),
            topic: Symbol::new(&env, "max"),
            sequence: u64::MAX,
            payload,
        };
        assert_eq!(entry.payload.len(), MAX_PAYLOAD_BYTES);
        assert_eq!(entry.sequence, u64::MAX);
    }

    #[test]
    fn validate_entry_rejects_empty_topic() {
        let env = Env::default();
        let entry = SinkEntry {
            source_contract: Address::generate(&env),
            topic: Symbol::new(&env, ""),
            sequence: 1,
            payload: Bytes::new(&env),
        };
        assert_eq!(
            EventSink::validate_entry(&env, &entry),
            Err(SinkError::EmptyTopic)
        );
    }

    #[test]
    fn validate_entry_rejects_zero_sequence() {
        let env = Env::default();
        let entry = SinkEntry {
            source_contract: Address::generate(&env),
            topic: Symbol::new(&env, "ok"),
            sequence: 0,
            payload: Bytes::new(&env),
        };
        assert_eq!(
            EventSink::validate_entry(&env, &entry),
            Err(SinkError::InvalidSequence)
        );
    }

    #[test]
    fn validate_entry_rejects_oversized_payload() {
        let env = Env::default();
        let payload = Bytes::from_slice(&env, &[1u8; (MAX_PAYLOAD_BYTES + 1) as usize]);
        let entry = SinkEntry {
            source_contract: Address::generate(&env),
            topic: Symbol::new(&env, "big"),
            sequence: 1,
            payload,
        };
        assert_eq!(
            EventSink::validate_entry(&env, &entry),
            Err(SinkError::PayloadTooLarge)
        );
    }

    #[test]
    fn validate_entry_accepts_valid_entry() {
        let env = Env::default();
        let entry = sample_entry(&env);
        assert_eq!(EventSink::validate_entry(&env, &entry), Ok(()));
    }
}
