//! Types for the cliff-vesting contract.

use soroban_sdk::{contracttype, Address};

// ---------------------------------------------------------------------------
// Role-based authorization model (issue #403)
//
// Roles are independent address slots, each governing a distinct set of
// operations.  No role shares another's authority.  Every role can be
// reassigned by the admin, two-step rotation available via `propose_admin`.
//
// | Role      | Operations permitted |
// |-----------|---------------------|
// | admin     | all setters, all role assignments |
// | creator   | create_schedule, batch_create |
// | revoker   | revoke_schedule (claws back unvested funds) |
// | pauser    | pause_schedule, resume_schedule |
//
// A single address may hold multiple roles simultaneously (e.g. admin and
// creator).  The contract enforces that a role address is never the zero
// address (which cannot sign) or the contract's own address.
// ---------------------------------------------------------------------------

/// Bitmask constants for the roles a schedule may grant to delegates.
/// These are the per-schedule delegation bits, separate from the contract-level
/// roles in `VestingConfig`.
pub mod role {
    /// Delegate may withdraw on behalf of the beneficiary.
    pub const WITHDRAW: u32 = 1 << 0;
    /// Delegate may revoke the schedule (sender-side).
    pub const REVOKE: u32 = 1 << 1;
    /// Delegate may pause/resume the schedule.
    pub const PAUSE: u32 = 1 << 2;
}

/// Lifecycle state of a vesting schedule.
#[contracttype]
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ScheduleStatus {
    /// Accruing normally.
    Active = 0,
    /// Accrual frozen by the pauser; beneficiary can still withdraw earned funds.
    Paused = 1,
    /// Sender revoked; unvested portion refunded; terminal.
    Revoked = 2,
    /// Fully claimed by beneficiary; terminal.
    Depleted = 3,
}

impl ScheduleStatus {
    pub fn is_terminal(&self) -> bool {
        matches!(self, ScheduleStatus::Revoked | ScheduleStatus::Depleted)
    }
}

/// A single cliff-vesting schedule.
///
/// One entry per schedule in persistent storage under `DataKey::Schedule(id)`.
/// Accrual is linear from `start_time` to `end_time`; withdrawals are blocked
/// until `cliff_time`.
#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct VestingSchedule {
    /// Party whose tokens are streaming out.
    pub grantor: Address,
    /// Party who receives the vested tokens.
    pub beneficiary: Address,
    /// SEP-41 token contract.
    pub token: Address,
    /// Total tokens deposited (reduced to `vested` on revoke).
    pub deposited: i128,
    /// Cumulative tokens claimed by the beneficiary.
    pub withdrawn: i128,
    /// Schedule start in Unix seconds.
    pub start_time: u64,
    /// Schedule end in Unix seconds.  Strictly > `start_time`.
    pub end_time: u64,
    /// Cliff gate in Unix seconds.  Within `[start_time, end_time]`.
    /// Withdrawals are blocked until this point, but accrual runs from
    /// `start_time`.
    pub cliff_time: u64,
    /// Instant the schedule was last paused.  `None` while active.
    pub paused_at: Option<u64>,
    /// Cumulative seconds spent paused (excluding the in-progress pause).
    pub paused_total: u64,
    /// Lifecycle state.
    pub status: ScheduleStatus,
}

/// Contract-level role configuration (issue #403).
///
/// Stored as a single instance-storage record so setters update all roles
/// atomically.
#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct VestingConfig {
    /// Full administrative authority.
    pub admin: Address,
    /// Address permitted to create new vesting schedules.
    pub creator: Address,
    /// Address permitted to revoke schedules (claw back unvested tokens).
    pub revoker: Address,
    /// Address permitted to pause and resume schedules.
    pub pauser: Address,
}

/// Storage keys.
///
/// `Config`, `PendingAdmin`, and `NextScheduleId` live in instance storage.
/// `Schedule(id)` entries live in persistent storage with their own TTLs.
#[contracttype]
#[repr(u32)]
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum DataKey {
    /// Instance storage. Role configuration.
    Config = 0,
    /// Instance storage. Pending next admin for two-step rotation.
    PendingAdmin = 1,
    /// Instance storage. Monotonic counter; next schedule ID to issue.
    NextScheduleId = 2,
    /// Persistent storage. One entry per vesting schedule.
    Schedule(u64) = 3,
}

#[cfg(test)]
mod tests {
    use super::*;
    use soroban_sdk::{testutils::Address as _, Env};

    fn addr(env: &Env) -> Address {
        Address::generate(env)
    }

    fn sample_schedule(env: &Env) -> VestingSchedule {
        VestingSchedule {
            grantor: addr(env),
            beneficiary: addr(env),
            token: addr(env),
            deposited: 1_000,
            withdrawn: 0,
            start_time: 100,
            end_time: 200,
            cliff_time: 150,
            paused_at: None,
            paused_total: 0,
            status: ScheduleStatus::Active,
        }
    }

    #[test]
    fn schedule_status_is_terminal_true_for_revoked_and_depleted() {
        assert!(ScheduleStatus::Revoked.is_terminal());
        assert!(ScheduleStatus::Depleted.is_terminal());
    }

    #[test]
    fn schedule_status_is_terminal_false_for_active_and_paused() {
        assert!(!ScheduleStatus::Active.is_terminal());
        assert!(!ScheduleStatus::Paused.is_terminal());
    }

    #[test]
    fn schedule_status_discriminants_are_stable() {
        assert_eq!(ScheduleStatus::Active as u32, 0);
        assert_eq!(ScheduleStatus::Paused as u32, 1);
        assert_eq!(ScheduleStatus::Revoked as u32, 2);
        assert_eq!(ScheduleStatus::Depleted as u32, 3);
    }

    #[test]
    fn schedule_status_equality_and_copy() {
        let s = ScheduleStatus::Active;
        let copied = s;
        assert_eq!(s, copied);
        assert_ne!(ScheduleStatus::Active, ScheduleStatus::Paused);
        assert_ne!(ScheduleStatus::Revoked, ScheduleStatus::Depleted);
    }

    #[test]
    fn vesting_schedule_equality_and_clone() {
        let env = Env::default();
        let s = sample_schedule(&env);
        let cloned = s.clone();
        assert_eq!(s, cloned);
    }

    #[test]
    fn vesting_schedule_field_boundaries() {
        let env = Env::default();
        let mut s = sample_schedule(&env);
        // Zero deposited/withdrawn is a valid boundary.
        s.deposited = 0;
        s.withdrawn = 0;
        assert_eq!(s.deposited, 0);
        assert_eq!(s.withdrawn, 0);
        // Cliff may equal start_time and end_time.
        s.cliff_time = s.start_time;
        assert_eq!(s.cliff_time, s.start_time);
        s.cliff_time = s.end_time;
        assert_eq!(s.cliff_time, s.end_time);
        // paused_at Some/None transitions.
        s.paused_at = Some(123);
        assert_eq!(s.paused_at, Some(123));
        s.paused_at = None;
        assert_eq!(s.paused_at, None);
    }

    #[test]
    fn vesting_schedule_status_transitions_reflected() {
        let env = Env::default();
        let mut s = sample_schedule(&env);
        assert!(!s.status.is_terminal());
        s.status = ScheduleStatus::Paused;
        assert!(!s.status.is_terminal());
        s.status = ScheduleStatus::Revoked;
        assert!(s.status.is_terminal());
        s.status = ScheduleStatus::Depleted;
        assert!(s.status.is_terminal());
    }

    #[test]
    fn vesting_config_equality_and_clone() {
        let env = Env::default();
        let cfg = VestingConfig {
            admin: addr(&env),
            creator: addr(&env),
            revoker: addr(&env),
            pauser: addr(&env),
        };
        let cloned = cfg.clone();
        assert_eq!(cfg, cloned);
    }

    #[test]
    fn vesting_config_distinct_roles_not_equal() {
        let env = Env::default();
        let a = addr(&env);
        let b = addr(&env);
        let cfg1 = VestingConfig {
            admin: a.clone(),
            creator: a.clone(),
            revoker: a.clone(),
            pauser: a.clone(),
        };
        let cfg2 = VestingConfig {
            admin: a.clone(),
            creator: b.clone(),
            revoker: a.clone(),
            pauser: a,
        };
        assert_ne!(cfg1, cfg2);
    }

    #[test]
    fn data_key_discriminants_and_variants() {
        assert_eq!(DataKey::Config as u32, 0);
        assert_eq!(DataKey::PendingAdmin as u32, 1);
        assert_eq!(DataKey::NextScheduleId as u32, 2);
        assert_eq!(DataKey::Schedule(0) as u32, 3);
        assert_eq!(DataKey::Schedule(42), DataKey::Schedule(42));
        assert_ne!(DataKey::Schedule(1), DataKey::Schedule(2));
        assert_ne!(DataKey::Config, DataKey::PendingAdmin);
    }

    #[test]
    fn role_bitmask_constants_are_distinct_bits() {
        assert_eq!(role::WITHDRAW, 1);
        assert_eq!(role::REVOKE, 2);
        assert_eq!(role::PAUSE, 4);
        assert_eq!(role::WITHDRAW & role::REVOKE, 0);
        assert_eq!(role::REVOKE & role::PAUSE, 0);
        assert_eq!(role::WITHDRAW & role::PAUSE, 0);
    }
}
