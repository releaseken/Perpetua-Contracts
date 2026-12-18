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
//!
//! # Integrator sequence
//!
//! Contract entry points must validate authorization and schedule/accounting
//! invariants, apply the state change, and then invoke the matching emission
//! helper with the resulting schedule snapshot. Helpers only publish ABI
//! events; they do not enforce permissions or validate business rules.

use soroban_sdk::{contractevent, symbol_short, Address, Env, Symbol};

use crate::types::{ScheduleStatus, VestingSchedule};

/// Payload emitted after a new vesting schedule is stored.
///
/// The topics identify the schedule, grantor, and beneficiary. The data fields
/// snapshot its token, deposit, and Unix-second schedule boundaries, including
/// the cliff that gates withdrawals.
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

/// Payload emitted after a beneficiary withdrawal.
///
/// `amount` is the payout for this withdrawal; `withdrawn`, `deposited`, and
/// `status` are the corresponding schedule values supplied by the caller.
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

/// Payload emitted after an active schedule is revoked.
///
/// The payload identifies the schedule parties and records the refund, vested
/// amount at revocation, cumulative withdrawals, and schedule end time.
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

/// Payload emitted when a schedule is paused; `paused_at` is Unix seconds.
#[contractevent]
pub struct SchedulePaused {
    #[topic]
    pub schedule_id: u64,
    pub paused_at: u64,
}

/// Payload emitted when a schedule is resumed.
///
/// `paused_duration` is the duration of this pause and `paused_total` is the
/// cumulative paused duration reported by the caller, both in seconds.
#[contractevent]
pub struct ScheduleResumed {
    #[topic]
    pub schedule_id: u64,
    pub paused_duration: u64,
    pub paused_total: u64,
}

/// Payload emitted after a schedule entry's TTL was extended.
#[contractevent]
pub struct TtlExtended {
    #[topic]
    pub schedule_id: u64,
    pub extended_to_ledgers: u32,
}

/// Payload emitted after a contract-level role was updated (issue #403).
#[contractevent]
pub struct RoleUpdated {
    /// Short symbol identifying which role was updated: "admin", "creator",
    /// "revoker", or "pauser".
    #[topic]
    pub role: Symbol,
    #[topic]
    pub new_holder: Address,
}

/// Payload emitted when a successor is nominated in the two-step admin flow.
#[contractevent]
pub struct AdminTransferProposed {
    #[topic]
    pub current: Address,
    #[topic]
    pub pending: Address,
}

/// Payload emitted after the nominated successor accepts the admin role.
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

/// Publish the schedule details after a successful creation.
///
/// `schedule_id` must be the identifier assigned to `s`, and `s` must contain
/// the validated schedule snapshot that was saved by the calling contract
/// entry point. This helper does not check creator authorization, schedule
/// bounds, or storage state. It publishes `schedule_created` and returns no
/// payload. A host failure during publication aborts the transaction.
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

/// Publish a beneficiary withdrawal and the resulting schedule snapshot.
///
/// Call after the withdrawal has passed authorization, cliff/availability, and
/// token-transfer checks, with `s` reflecting the resulting stored schedule.
/// `amount` is the positive amount paid by this operation. This helper performs
/// none of those checks itself; it publishes `withdrawn` and returns no
/// payload. A host failure during publication aborts the transaction.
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

/// Publish the results of revoking a schedule.
///
/// Call after revocation authorization and state/accounting checks have
/// succeeded. `s` is the schedule snapshot used for the event,
/// `refunded` is the amount returned to the grantor, and `vested_at_revoke`
/// is the vested amount calculated at revocation. This helper does not
/// authorize the revoker or validate the amounts; it publishes `revoked` and
/// returns no payload. A host failure during publication aborts the
/// transaction.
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

/// Publish the instant a schedule was paused.
///
/// Call after the caller has passed pauser authorization and the schedule has
/// transitioned to its paused state. `paused_at` is the pause timestamp in
/// Unix seconds. This helper does not validate authorization or state; it
/// publishes `schedule_paused` and returns no payload. A host failure during
/// publication aborts the transaction.
pub fn schedule_paused(env: &Env, schedule_id: u64, paused_at: u64) {
    SchedulePaused {
        schedule_id,
        paused_at,
    }
    .publish(env);
}

/// Publish the duration and cumulative total for a resumed schedule.
///
/// Call after the authorized resume operation has updated the schedule.
/// Both duration values are in seconds. This helper does not validate the
/// transition or perform authorization and returns no payload.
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

/// Publish the ledger target after extending a schedule entry's TTL.
///
/// Call after the storage entry has been extended; this helper does not modify
/// storage or validate the identifier. It returns no payload.
pub fn ttl_extended(env: &Env, schedule_id: u64, extended_to_ledgers: u32) {
    TtlExtended {
        schedule_id,
        extended_to_ledgers,
    }
    .publish(env);
}

/// Publish a role change after it has been authorized and applied.
///
/// `role` is the short role symbol and `new_holder` is the resulting address.
/// This helper does not authorize or validate the role change and returns no
/// payload.
pub fn role_updated(env: &Env, role: &str, new_holder: Address) {
    RoleUpdated {
        role: symbol_short!(role),
        new_holder,
    }
    .publish(env);
}
