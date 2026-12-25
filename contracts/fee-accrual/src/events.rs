//! Event payloads and emission helpers for fee-accrual operations.
//!
//! # Integrator sequence
//!
//! Validate authorization, inputs, and accounting invariants in the contract
//! entry point; commit the corresponding state change; then call the matching
//! helper with that committed snapshot. These helpers only publish ABI events
//! and do not enforce permissions or validate business rules.

use soroban_sdk::{contracttype, Address, Env, Symbol};

#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
/// Payload emitted when fee amounts are accrued for a stream.
///
/// The accounting values are expected to satisfy
/// `gross_amount = protocol_fee + keeper_fee + net_amount`; the contract
/// validates this invariant before calling the emission helper.
pub struct FeeAccruedEvent {
    pub stream_id: u64,
    pub gross_amount: i128,
    pub protocol_fee: i128,
    pub keeper_fee: i128,
    pub net_amount: i128,
}

#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
/// Payload emitted when protocol or keeper fees are claimed.
///
/// `recipient` is the address receiving the claim, and the two fee fields
/// describe the amounts claimed from their respective balances.
pub struct FeeClaimedEvent {
    pub stream_id: u64,
    pub recipient: Address,
    pub protocol_fee: i128,
    pub keeper_fee: i128,
}

#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
/// Snapshot of the fee configuration after a successful configuration update.
///
/// Fee rates are expressed in basis points and are bounded by 10,000 (100%);
/// `keeper_split_bps` is the keeper's share of the total fee.
pub struct FeeConfigUpdatedEvent {
    pub fee_admin: Address,
    pub fee_recipient: Address,
    pub protocol_fee_bps: u32,
    pub keeper_split_bps: u32,
}

#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
/// Records a role change, including the role identifier and both holders.
pub struct RoleUpdatedEvent {
    pub role: Symbol,
    pub old_holder: Address,
    pub new_holder: Address,
}

#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
/// Records the current administrator's nomination of a proposed successor.
pub struct AdminProposedEvent {
    pub current_admin: Address,
    pub proposed_admin: Address,
}

#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
/// Records a completed two-step administrator transfer.
pub struct AdminTransferredEvent {
    pub old_admin: Address,
    pub new_admin: Address,
}

#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
/// Records a pause-state change and the address that initiated it.
pub struct PauseStatusEvent {
    pub paused: bool,
    pub caller: Address,
}

#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
/// Totals for one successful batch fee settlement.
///
/// The amount fields aggregate the corresponding per-stream fee amounts;
/// `streams_processed` is the number of streams included in that settlement.
pub struct BatchFeeSettledEvent {
    pub caller: Address,
    pub recipient: Address,
    pub streams_processed: u32,
    pub total_gross_amount: i128,
    pub total_protocol_fee: i128,
    pub total_keeper_fee: i128,
    pub total_net_amount: i128,
}

#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
/// Records the ledger target to which a stream fee entry's TTL was extended.
pub struct TtlExtendedEvent {
    pub stream_id: u64,
    pub extended_to_ledgers: u32,
}

/// Publish a stream's accrued fee breakdown.
///
/// Call only after the contract has successfully validated and stored the
/// accrual. `stream_id` must identify that stream, and all amounts must be
/// non-negative and satisfy
/// `gross_amount = protocol_fee + keeper_fee + net_amount`. This helper does
/// not validate accounting or authorization; callers must enforce both before
/// emitting. It publishes the `fee_accrued` topic and returns no payload.
///
/// A Soroban host failure while publishing aborts the invocation and its
/// transaction; this helper does not return a recoverable error.
pub fn emit_fee_accrued(
    env: &Env,
    stream_id: u64,
    gross_amount: i128,
    protocol_fee: i128,
    keeper_fee: i128,
    net_amount: i128,
) {
    let topics = (Symbol::new(env, "fee_accrued"), stream_id);
    let event = FeeAccruedEvent {
        stream_id,
        gross_amount,
        protocol_fee,
        keeper_fee,
        net_amount,
    };
    env.events().publish(topics, event);
}

/// Publish a protocol- or keeper-fee claim for a stream.
///
/// Call after the claim has passed authorization and accounting checks and
/// the claimed balance has been updated. `stream_id` identifies the stream;
/// `recipient` receives the claim; `protocol_fee` and `keeper_fee` are the
/// respective claimed amounts (a claim may have zero in one component). This
/// helper performs no authorization or amount validation. It publishes the
/// `fee_claimed` topic and returns no payload.
///
/// A Soroban host failure while publishing aborts the invocation and its
/// transaction; this helper does not return a recoverable error.
pub fn emit_fee_claimed(
    env: &Env,
    stream_id: u64,
    recipient: &Address,
    protocol_fee: i128,
    keeper_fee: i128,
) {
    let topics = (Symbol::new(env, "fee_claimed"), stream_id, recipient);
    let event = FeeClaimedEvent {
        stream_id,
        recipient: recipient.clone(),
        protocol_fee,
        keeper_fee,
    };
    env.events().publish(topics, event);
}

/// Publish the complete fee configuration after a successful update.
///
/// The caller must enforce the configuration bounds (`protocol_fee_bps` and
/// `keeper_split_bps` are each at most 10,000) and authorize the update before
/// calling this helper. It does not check either condition. The addresses and
/// rates are recorded in the `fee_config_updated` event; the function returns
/// no payload.
///
/// A Soroban host failure while publishing aborts the invocation and its
/// transaction; this helper does not return a recoverable error.
pub fn emit_config_updated(
    env: &Env,
    fee_admin: &Address,
    fee_recipient: &Address,
    protocol_fee_bps: u32,
    keeper_split_bps: u32,
) {
    let topics = (Symbol::new(env, "fee_config_updated"),);
    let event = FeeConfigUpdatedEvent {
        fee_admin: fee_admin.clone(),
        fee_recipient: fee_recipient.clone(),
        protocol_fee_bps,
        keeper_split_bps,
    };
    env.events().publish(topics, event);
}

/// Publish a role change after the caller has authorized and applied it.
///
/// `role` identifies the changed role, and `old_holder`/`new_holder` record
/// the previous and current addresses. This helper performs no authorization
/// or role validation; it publishes the `role_updated` topic and returns no
/// payload.
///
/// A Soroban host failure while publishing aborts the invocation and its
/// transaction; this helper does not return a recoverable error.
pub fn emit_role_updated(
    env: &Env,
    role: Symbol,
    old_holder: &Address,
    new_holder: &Address,
) {
    let topics = (Symbol::new(env, "role_updated"), role);
    let event = RoleUpdatedEvent {
        role,
        old_holder: old_holder.clone(),
        new_holder: new_holder.clone(),
    };
    env.events().publish(topics, event);
}

/// Publish the address nominated as the next administrator.
///
/// Call after the contract has authorized the current administrator and
/// stored the pending nomination. This helper performs no authorization or
/// state validation and returns no payload.
pub fn emit_admin_proposed(env: &Env, current_admin: &Address, proposed_admin: &Address) {
    let topics = (Symbol::new(env, "admin_proposed"),);
    let event = AdminProposedEvent {
        current_admin: current_admin.clone(),
        proposed_admin: proposed_admin.clone(),
    };
    env.events().publish(topics, event);
}

/// Publish a completed administrator transfer.
///
/// Call after the nominated administrator has accepted and the contract state
/// has been updated. This helper performs no authorization or state validation
/// and returns no payload.
pub fn emit_admin_transferred(env: &Env, old_admin: &Address, new_admin: &Address) {
    let topics = (Symbol::new(env, "admin_transferred"),);
    let event = AdminTransferredEvent {
        old_admin: old_admin.clone(),
        new_admin: new_admin.clone(),
    };
    env.events().publish(topics, event);
}

/// Publish the contract's pause status and the initiating address.
///
/// The caller must authorize and apply the pause-state change before emitting;
/// this helper does not enforce either requirement and returns no payload.
pub fn emit_pause_status(env: &Env, paused: bool, caller: &Address) {
    let topics = (Symbol::new(env, "fee_pause_status"),);
    let event = PauseStatusEvent {
        paused,
        caller: caller.clone(),
    };
    env.events().publish(topics, event);
}

#[allow(clippy::too_many_arguments)]
/// Publish aggregate amounts for a completed batch settlement.
///
/// Call only after the batch succeeds and its accounting is committed.
/// `caller` and `recipient` identify the settlement parties;
/// `streams_processed` and the totals describe the completed batch. This
/// helper does not validate batch bounds, totals, or authorization. It returns
/// no payload.
pub fn emit_batch_fee_settled(
    env: &Env,
    caller: &Address,
    recipient: &Address,
    streams_processed: u32,
    total_gross_amount: i128,
    total_protocol_fee: i128,
    total_keeper_fee: i128,
    total_net_amount: i128,
) {
    let topics = (Symbol::new(env, "batch_fee_settled"), caller, recipient);
    let event = BatchFeeSettledEvent {
        caller: caller.clone(),
        recipient: recipient.clone(),
        streams_processed,
        total_gross_amount,
        total_protocol_fee,
        total_keeper_fee,
        total_net_amount,
    };
    env.events().publish(topics, event);
}

/// Publish the TTL extension target for a stream fee entry.
///
/// Call after the persistent entry's TTL has been extended.
/// `extended_to_ledgers` is the resulting target ledger count. This helper
/// does not extend storage or validate the stream identifier and returns no
/// payload.
pub fn emit_ttl_extended(env: &Env, stream_id: u64, extended_to_ledgers: u32) {
    let topics = (Symbol::new(env, "fee_ttl_extended"), stream_id);
    let event = TtlExtendedEvent {
        stream_id,
        extended_to_ledgers,
    };
    env.events().publish(topics, event);
}
