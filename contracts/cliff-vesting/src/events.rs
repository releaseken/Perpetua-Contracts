//! Event definitions for the cliff-vesting contract.
//!
//! Every state change emits exactly one event.  Topic layout and struct fields
//! are ABI: additive (new trailing field) is compatible; reordering or removal
//! is a breaking change.
//!
//! # Topic inventory (must remain unique)
//!
//! | struct                   | topic[0]                 |
//! |--------------------------|--------------------------|
//! | `ScheduleCreated`        | `schedule_created`       |
//! | `Withdrawn`              | `withdrawn`              |
//! | `Revoked`                | `revoked`                |
//! | `SchedulePaused`         | `schedule_paused`        |
//! | `ScheduleResumed`        | `schedule_resumed`       |
//! | `TtlExtended`            | `ttl_extended`           |
//! | `RoleUpdated`            | `role_updated`           |
//! | `AdminTransferProposed`  | `admin_transfer_proposed`|
//! | `AdminTransferred`       | `admin_transferred`      |

use soroban_sdk::{contractevent, symbol_short, Address, Env, Symbol};

use crate::types::{ScheduleStatus, VestingSchedule};

/// A new vesting schedule was created.
#[contractevent]
pub struct ScheduleCreated {
    #[topic]
    pub schedule_id: u64,
    #[topic]
    pub grantor: Address,
    #[topic]
    pub beneficiary: Address,
    pub token: Address,
    pub deposited: i128,
    pub start_time: u64,
    pub end_time: u64,
    pub cliff_time: u64,
}

/// The beneficiary claimed tokens.
#[contractevent]
pub struct Withdrawn {
    #[topic]
    pub schedule_id: u64,
    #[topic]
    pub beneficiary: Address,
    pub amount: i128,
    pub withdrawn: i128,
    pub deposited: i128,
    pub status: ScheduleStatus,
}

/// The grantor revoked an active schedule.
#[contractevent]
pub struct Revoked {
    #[topic]
    pub schedule_id: u64,
    #[topic]
    pub grantor: Address,
    #[topic]
    pub beneficiary: Address,
    pub refunded: i128,
    pub vested: i128,
    pub withdrawn: i128,
    pub end_time: u64,
}

/// A schedule was paused.
#[contractevent]
pub struct SchedulePaused {
    #[topic]
    pub schedule_id: u64,
    pub paused_at: u64,
}

/// A schedule was resumed.
#[contractevent]
pub struct ScheduleResumed {
    #[topic]
    pub schedule_id: u64,
    pub paused_duration: u64,
    pub paused_total: u64,
}

/// A schedule entry's TTL was extended.
#[contractevent]
pub struct TtlExtended {
    #[topic]
    pub schedule_id: u64,
    pub extended_to_ledgers: u32,
}

/// A contract-level role was updated (issue #403).
#[contractevent]
pub struct RoleUpdated {
    /// Short symbol identifying which role was updated: "admin", "creator",
    /// "revoker", or "pauser".
    #[topic]
    pub role: Symbol,
    #[topic]
    pub new_holder: Address,
}

/// Two-step admin rotation: a successor was nominated.
#[contractevent]
pub struct AdminTransferProposed {
    #[topic]
    pub current: Address,
    #[topic]
    pub pending: Address,
}

/// Two-step admin rotation: the successor accepted and took over.
#[contractevent]
pub struct AdminTransferred {
    #[topic]
    pub previous: Address,
    #[topic]
    pub new: Address,
}

// ---------------------------------------------------------------------------
// Emission helpers
// ---------------------------------------------------------------------------

pub fn schedule_created(env: &Env, schedule_id: u64, s: &VestingSchedule) {
    ScheduleCreated {
        schedule_id,
        grantor: s.grantor.clone(),
        beneficiary: s.beneficiary.clone(),
        token: s.token.clone(),
        deposited: s.deposited,
        start_time: s.start_time,
        end_time: s.end_time,
        cliff_time: s.cliff_time,
    }
    .publish(env);
}

pub fn withdrawn(env: &Env, schedule_id: u64, s: &VestingSchedule, amount: i128) {
    Withdrawn {
        schedule_id,
        beneficiary: s.beneficiary.clone(),
        amount,
        withdrawn: s.withdrawn,
        deposited: s.deposited,
        status: s.status,
    }
    .publish(env);
}

pub fn revoked(env: &Env, schedule_id: u64, s: &VestingSchedule, refunded: i128, vested_at_revoke: i128) {
    Revoked {
        schedule_id,
        grantor: s.grantor.clone(),
        beneficiary: s.beneficiary.clone(),
        refunded,
        vested: vested_at_revoke,
        withdrawn: s.withdrawn,
        end_time: s.end_time,
    }
    .publish(env);
}

pub fn schedule_paused(env: &Env, schedule_id: u64, paused_at: u64) {
    SchedulePaused {
        schedule_id,
        paused_at,
    }
    .publish(env);
}

pub fn schedule_resumed(
    env: &Env,
    schedule_id: u64,
    paused_duration: u64,
    paused_total: u64,
) {
    ScheduleResumed {
        schedule_id,
        paused_duration,
        paused_total,
    }
    .publish(env);
}

pub fn ttl_extended(env: &Env, schedule_id: u64, extended_to_ledgers: u32) {
    TtlExtended {
        schedule_id,
        extended_to_ledgers,
    }
    .publish(env);
}

pub fn role_updated(env: &Env, role: &str, new_holder: Address) {
    RoleUpdated {
        role: symbol_short!(role),
        new_holder,
    }
    .publish(env);
}

#[cfg(test)]
mod tests {
    use super::*;
    use soroban_sdk::testutils::Events as _;
    use soroban_sdk::{vec, IntoVal, TryFromVal};

    fn make_schedule(env: &Env) -> VestingSchedule {
        VestingSchedule {
            grantor: Address::generate(env),
            beneficiary: Address::generate(env),
            token: Address::generate(env),
            deposited: 1_000,
            withdrawn: 250,
            start_time: 100,
            end_time: 1_000,
            cliff_time: 200,
            status: ScheduleStatus::Active,
        }
    }

    #[test]
    fn schedule_created_emits_expected_event() {
        let env = Env::default();
        let s = make_schedule(&env);
        schedule_created(&env, 7, &s);

        let events = env.events().all();
        assert_eq!(events.len(), 1);
        let (_, topics, data) = events.get(0).unwrap();
        assert_eq!(topics.len(), 3);
        assert_eq!(u64::try_from_val(&env, &topics.get(0).unwrap()).unwrap(), 7);
        assert_eq!(
            Address::try_from_val(&env, &topics.get(1).unwrap()).unwrap(),
            s.grantor
        );
        assert_eq!(
            Address::try_from_val(&env, &topics.get(2).unwrap()).unwrap(),
            s.beneficiary
        );
        let expected: soroban_sdk::Vec<soroban_sdk::Val> = vec![
            &env,
            s.token.clone().into_val(&env),
            s.deposited.into_val(&env),
            s.start_time.into_val(&env),
            s.end_time.into_val(&env),
            s.cliff_time.into_val(&env),
        ];
        assert_eq!(data, expected.into_val(&env));
    }

    #[test]
    fn schedule_created_boundary_zero_values() {
        let env = Env::default();
        let mut s = make_schedule(&env);
        s.deposited = 0;
        s.start_time = 0;
        s.end_time = 0;
        s.cliff_time = 0;
        schedule_created(&env, 0, &s);

        let events = env.events().all();
        assert_eq!(events.len(), 1);
        let (_, topics, _) = events.get(0).unwrap();
        assert_eq!(u64::try_from_val(&env, &topics.get(0).unwrap()).unwrap(), 0);
    }

    #[test]
    fn withdrawn_emits_expected_event() {
        let env = Env::default();
        let s = make_schedule(&env);
        withdrawn(&env, 3, &s, 125);

        let events = env.events().all();
        assert_eq!(events.len(), 1);
        let (_, topics, data) = events.get(0).unwrap();
        assert_eq!(topics.len(), 2);
        assert_eq!(u64::try_from_val(&env, &topics.get(0).unwrap()).unwrap(), 3);
        assert_eq!(
            Address::try_from_val(&env, &topics.get(1).unwrap()).unwrap(),
            s.beneficiary
        );
        let expected: soroban_sdk::Vec<soroban_sdk::Val> = vec![
            &env,
            125i128.into_val(&env),
            s.withdrawn.into_val(&env),
            s.deposited.into_val(&env),
            s.status.into_val(&env),
        ];
        assert_eq!(data, expected.into_val(&env));
    }

    #[test]
    fn withdrawn_zero_amount_boundary() {
        let env = Env::default();
        let s = make_schedule(&env);
        withdrawn(&env, 0, &s, 0);

        let events = env.events().all();
        assert_eq!(events.len(), 1);
        let (_, _, data) = events.get(0).unwrap();
        let expected: soroban_sdk::Vec<soroban_sdk::Val> = vec![
            &env,
            0i128.into_val(&env),
            s.withdrawn.into_val(&env),
            s.deposited.into_val(&env),
            s.status.into_val(&env),
        ];
        assert_eq!(data, expected.into_val(&env));
    }

    #[test]
    fn revoked_emits_expected_event() {
        let env = Env::default();
        let s = make_schedule(&env);
        revoked(&env, 9, &s, 500, 300);

        let events = env.events().all();
        assert_eq!(events.len(), 1);
        let (_, topics, data) = events.get(0).unwrap();
        assert_eq!(topics.len(), 3);
        assert_eq!(u64::try_from_val(&env, &topics.get(0).unwrap()).unwrap(), 9);
        assert_eq!(
            Address::try_from_val(&env, &topics.get(1).unwrap()).unwrap(),
            s.grantor
        );
        assert_eq!(
            Address::try_from_val(&env, &topics.get(2).unwrap()).unwrap(),
            s.beneficiary
        );
        let expected: soroban_sdk::Vec<soroban_sdk::Val> = vec![
            &env,
            500i128.into_val(&env),
            300i128.into_val(&env),
            s.withdrawn.into_val(&env),
            s.end_time.into_val(&env),
        ];
        assert_eq!(data, expected.into_val(&env));
    }

    #[test]
    fn revoked_zero_refund_boundary() {
        let env = Env::default();
        let s = make_schedule(&env);
        revoked(&env, 0, &s, 0, 0);

        let events = env.events().all();
        assert_eq!(events.len(), 1);
        let (_, _, data) = events.get(0).unwrap();
        let expected: soroban_sdk::Vec<soroban_sdk::Val> = vec![
            &env,
            0i128.into_val(&env),
            0i128.into_val(&env),
            s.withdrawn.into_val(&env),
            s.end_time.into_val(&env),
        ];
        assert_eq!(data, expected.into_val(&env));
    }

    #[test]
    fn schedule_paused_emits_expected_event() {
        let env = Env::default();
        schedule_paused(&env, 42, 1_234);

        let events = env.events().all();
        assert_eq!(events.len(), 1);
        let (_, topics, data) = events.get(0).unwrap();
        assert_eq!(topics.len(), 1);
        assert_eq!(u64::try_from_val(&env, &topics.get(0).unwrap()).unwrap(), 42);
        let expected: soroban_sdk::Vec<soroban_sdk::Val> = vec![&env, 1_234u64.into_val(&env)];
        assert_eq!(data, expected.into_val(&env));
    }

    #[test]
    fn schedule_paused_zero_boundary() {
        let env = Env::default();
        schedule_paused(&env, 0, 0);

        let events = env.events().all();
        assert_eq!(events.len(), 1);
        let (_, topics, data) = events.get(0).unwrap();
        assert_eq!(u64::try_from_val(&env, &topics.get(0).unwrap()).unwrap(), 0);
        let expected: soroban_sdk::Vec<soroban_sdk::Val> = vec![&env, 0u64.into_val(&env)];
        assert_eq!(data, expected.into_val(&env));
    }

    #[test]
    fn schedule_resumed_emits_expected_event() {
        let env = Env::default();
        schedule_resumed(&env, 5, 10, 20);

        let events = env.events().all();
        assert_eq!(events.len(), 1);
        let (_, topics, data) = events.get(0).unwrap();
        assert_eq!(u64::try_from_val(&env, &topics.get(0).unwrap()).unwrap(), 5);
        let expected: soroban_sdk::Vec<soroban_sdk::Val> =
            vec![&env, 10u64.into_val(&env), 20u64.into_val(&env)];
        assert_eq!(data, expected.into_val(&env));
    }

    #[test]
    fn ttl_extended_emits_expected_event() {
        let env = Env::default();
        ttl_extended(&env, 11, 500);

        let events = env.events().all();
        assert_eq!(events.len(), 1);
        let (_, topics, data) = events.get(0).unwrap();
        assert_eq!(u64::try_from_val(&env, &topics.get(0).unwrap()).unwrap(), 11);
        let expected: soroban_sdk::Vec<soroban_sdk::Val> = vec![&env, 500u32.into_val(&env)];
        assert_eq!(data, expected.into_val(&env));
    }

    #[test]
    fn role_updated_emits_expected_event() {
        let env = Env::default();
        let holder = Address::generate(&env);
        role_updated(&env, "admin", holder.clone());

        let events = env.events().all();
        assert_eq!(events.len(), 1);
        let (_, topics, _) = events.get(0).unwrap();
        assert_eq!(topics.len(), 2);
        assert_eq!(
            Symbol::try_from_val(&env, &topics.get(0).unwrap()).unwrap(),
            symbol_short!("admin")
        );
        assert_eq!(
            Address::try_from_val(&env, &topics.get(1).unwrap()).unwrap(),
            holder
        );
    }
}
