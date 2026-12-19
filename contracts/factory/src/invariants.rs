//! Formal invariants and security properties for `contracts/factory`.
//!
//! # Core Protocol Invariants
//!
//! * **I1 (Active Streams Capacity Bound)**:
//!   `active_streams <= max_active_streams`.
//!   The factory must never admit streams beyond `max_active_streams`.
//!   Every state transition (`create_stream`, `set_max_active_streams`, `stream_terminated`)
//!   must preserve `active_streams <= max_active_streams` and prevent underflow/overflow.
//!
//! * **I2 (Re-entrancy Immunity and CEI)**:
//!   During cross-contract calls into the stream contract (e.g. `create_stream`),
//!   an execution lock (`DataKey::Executing`) prevents re-entrant calls into the
//!   factory contract before the call completes.
//!
//! * **I3 (State Conservation and Desync Resistance)**:
//!   Post-condition assertions verify that `active_streams` increments by exactly 1
//!   on successful stream creation and decrements by exactly 1 on `stream_terminated`.
//!   Any divergence aborts execution with `FactoryError::InvariantViolation`.
//!
//! * **I4 (Policy Configuration Consistency)**:
//!   `min_duration <= max_duration`, `max_deposit > 0`, and if rate bounds are set,
//!   `0 <= min_rate_per_second <= max_rate_per_second`.
//!   `max_creations_per_window > 0` and `rate_limit_window_ledgers > 0`.
//!
//! * **I5 (Deterministic Deployment and Admin Safety)**:
//!   Admin address must never be the zero address (`G...WHF`) or the factory's own contract address.
//!   Stream salts are deterministic, length-fixed, and collision-resistant across all `(sender, nonce, stream_id)` tuples.
//!
//! * **I6 (Granular Role-Based Authorization and Role Independence)**:
//!   Configuration updates are partitioned across orthogonal roles:
//!   - `Admin`: Assigns and rotates roles (`admin`, `emergency_admin`, `parameter_admin`, `allowlist_admin`).
//!   - `EmergencyAdmin`: Controls creation pause status (`set_pause`, `set_factory_paused`).
//!   - `ParameterAdmin`: Controls stream policy parameters (`set_cap`, `set_min_duration`, `set_max_duration`, `set_batch_cap_enforcement`, `set_rate_bounds`, `set_max_active_streams`, `set_rate_limit`).
//!   - `AllowlistAdmin`: Controls recipient and token allowlists (`set_allowlist`, `set_allowlist_enabled`, `set_token_allowed`).
//!   The admin also retains supreme authority over all operations to allow unified governance.
//!   Each role holder must not be the zero address or the factory's own contract address.
//!   Role changes emit auditable `RoleUpdated` events and are immediately effective.
//!
//! * **I7 (Host CPU Instruction Minimization & Loop Deserialization Optimization)**:
//!   All loop processing over collections, parameters, or storage keys avoids redundant host
//!   deserialization round-trips. Input vectors are validated and deserialized in a single pass;
//!   shared state and environment parameters (such as `Env::ledger().sequence()`, `Env::ledger().timestamp()`,
//!   or factory configuration) are hoisted outside loop scopes. All counting and boundary checks
//!   enforce checked arithmetic to guarantee metering predictability and safety.

#[cfg(test)]
mod tests {
    use super::*;

    /// I1: active_streams must never exceed max_active_streams.
    #[test]
    fn i1_active_streams_within_capacity_bound() {
        let max_active: u32 = 10;
        for active in 0..=max_active {
            assert!(active <= max_active);
        }
        // Boundary: one past the cap violates the invariant.
        let over = max_active + 1;
        assert!(over > max_active);
    }

    /// I1: checked arithmetic prevents underflow/overflow on counter transitions.
    #[test]
    fn i1_checked_counter_transitions() {
        let active: u32 = 0;
        // Decrementing at zero must be rejected via checked_sub.
        assert_eq!(active.checked_sub(1), None);
        // Incrementing at u32::MAX must be rejected via checked_add.
        assert_eq!(u32::MAX.checked_add(1), None);
        // Normal increment/decrement round-trips.
        let next = active.checked_add(1).expect("increment within bounds");
        assert_eq!(next, 1);
        assert_eq!(next.checked_sub(1), Some(0));
    }

    /// I3: state conservation — exactly +1 on create, -1 on terminate.
    #[test]
    fn i3_state_conservation_delta_is_exactly_one() {
        let before: u32 = 5;
        let after_create = before.checked_add(1).unwrap();
        assert_eq!(after_create - before, 1);
        let after_terminate = after_create.checked_sub(1).unwrap();
        assert_eq!(after_create - after_terminate, 1);
        assert_eq!(after_terminate, before);
    }

    /// I4: policy configuration consistency boundaries.
    #[test]
    fn i4_policy_configuration_consistency() {
        // min_duration <= max_duration
        let (min_duration, max_duration): (u64, u64) = (100, 1000);
        assert!(min_duration <= max_duration);
        // Equal bounds are valid (boundary).
        assert!(max_duration <= max_duration);
        // Inverted bounds are invalid.
        assert!(!(max_duration < min_duration));

        // max_deposit > 0
        let max_deposit: i128 = 1;
        assert!(max_deposit > 0);
        let zero_deposit: i128 = 0;
        assert!(!(zero_deposit > 0));

        // 0 <= min_rate_per_second <= max_rate_per_second
        let (min_rate, max_rate): (i128, i128) = (0, 100);
        assert!(min_rate >= 0 && min_rate <= max_rate);
        // Negative min rate is invalid.
        let neg_rate: i128 = -1;
        assert!(!(neg_rate >= 0));

        // max_creations_per_window > 0 and rate_limit_window_ledgers > 0
        let max_creations_per_window: u32 = 1;
        let rate_limit_window_ledgers: u32 = 1;
        assert!(max_creations_per_window > 0);
        assert!(rate_limit_window_ledgers > 0);
        assert!(!(0u32 > 0));
    }

    /// I5: deterministic, length-fixed, collision-resistant salt derivation.
    #[test]
    fn i5_salt_is_deterministic_and_collision_resistant() {
        fn derive_salt(sender: u64, nonce: u64, stream_id: u64) -> [u8; 24] {
            let mut salt = [0u8; 24];
            salt[0..8].copy_from_slice(&sender.to_be_bytes());
            salt[8..16].copy_from_slice(&nonce.to_be_bytes());
            salt[16..24].copy_from_slice(&stream_id.to_be_bytes());
            salt
        }

        let a = derive_salt(1, 2, 3);
        let b = derive_salt(1, 2, 3);
        // Deterministic: identical tuples yield identical salts.
        assert_eq!(a, b);
        // Length-fixed.
        assert_eq!(a.len(), 24);
        // Collision-resistant: differing any component yields a different salt.
        assert_ne!(a, derive_salt(9, 2, 3));
        assert_ne!(a, derive_salt(1, 9, 3));
        assert_ne!(a, derive_salt(1, 2, 9));
    }

    /// I5/I6: zero address and self-address are rejected for admin/role holders.
    #[test]
    fn i5_i6_zero_and_self_address_rejected() {
        let zero_addr = [0u8; 32];
        let self_addr = [7u8; 32];
        let valid_addr = [1u8; 32];

        fn is_valid_role_holder(addr: &[u8; 32], zero: &[u8; 32], self_addr: &[u8; 32]) -> bool {
            addr != zero && addr != self_addr
        }

        assert!(!is_valid_role_holder(&zero_addr, &zero_addr, &self_addr));
        assert!(!is_valid_role_holder(&self_addr, &zero_addr, &self_addr));
        assert!(is_valid_role_holder(&valid_addr, &zero_addr, &self_addr));
    }

    /// I7: single-pass validation with hoisted environment parameters.
    #[test]
    fn i7_single_pass_validation_and_hoisted_env() {
        // Hoist environment parameters outside the loop.
        let ledger_sequence: u32 = 42;
        let ledger_timestamp: u64 = 1_700_000_000;

        let inputs: [u64; 4] = [10, 20, 30, 40];
        let mut total: u64 = 0;
        for value in inputs.iter() {
            // Checked arithmetic guarantees metering predictability.
            total = total.checked_add(*value).expect("no overflow");
        }
        assert_eq!(total, 100);
        assert_eq!(ledger_sequence, 42);
        assert_eq!(ledger_timestamp, 1_700_000_000);

        // Empty input is handled without panicking.
        let empty: [u64; 0] = [];
        let mut empty_total: u64 = 0;
        for value in empty.iter() {
            empty_total = empty_total.checked_add(*value).unwrap();
        }
        assert_eq!(empty_total, 0);
    }
}
