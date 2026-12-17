//! Event definitions and emission for the dispute-window contract.
//!
//! # Contract
//!
//! * Every state change emits exactly one event.
//! * Events use `#[contractevent]`, so schemas appear in the contract's
//!   interface spec.  Tooling generates typed decoders from that spec.
//! * `topic[0]` is the struct name in `snake_case` (SDK-derived).
//! * `stream_id` is always a topic so indexers can filter by stream.
//! * Addresses that an indexer routes on are marked `#[topic]`.
//!
//! # Additive versioning rule
//!
//! Appending a field at the end of a struct is a compatible change.
//! Reordering, removing, or re-topicking a field, or renaming the struct,
//! is an **incompatible breaking change** that requires a `V2` struct.
//!
//! # Namespace uniqueness
//!
//! No two structs may share the same `snake_case` derivation.  The uniqueness
//! of `EVENT_TOPIC_NAMES` is enforced by
//! `test::events::test_all_event_topic_names_are_unique`.
//!
//! # Lifecycle overview
//!
//! A dispute window progresses through the following event sequence:
//!
//! 1. [`window_opened`] — the admin opens the window with a `deadline`.
//! 2. [`claim_submitted`] — claimants submit claims before the deadline.
//! 3. [`claim_decided`] — the arbiter approves or denies each claim.
//! 4. [`claim_settled`] — an approved claimant settles and receives funds.
//! 5. [`window_closed`] — the admin closes the window (or the deadline passes).
//! 6. [`window_finalised`] — the arbiter finalises the window; no further
//!    decisions are possible.
//!
//! # Usage example
//!
//! ```ignore
//! // Inside a contract entry point, after validating authorization and state:
//! events::window_opened(&env, &admin, env.ledger().timestamp(), deadline);
//! events::claim_submitted(&env, stream_id, &claimant, amount, env.ledger().timestamp());
//! ```
//!
//! # Authorization and error semantics
//!
//! The emission helpers in this module are pure publishers: they perform no
//! authorization checks and return no `Result`.  Callers **must** validate
//! authorization (e.g. `admin.require_auth()`, `arbiter.require_auth()`,
//! `claimant.require_auth()`) and all state preconditions *before* invoking
//! them.  Because a failed contract call rolls back its events, emitting an
//! event and then failing later in the same invocation is safe, but emitting
//! without first validating preconditions can produce misleading logs if the
//! call succeeds.

use soroban_sdk::{contractevent, Address, Env, String};

use crate::types::ClaimStatus;

/// Canonical inventory of every event's `topic[0]` namespace symbol.
///
/// **Invariant**: every entry is unique.  Enforced by the events test.
pub const EVENT_TOPIC_NAMES: [&str; 7] = [
    "window_opened",
    "window_closed",
    "window_finalised",
    "claim_submitted",
    "claim_decided",
    "claim_settled",
    "claim_ttl_extended",
];

// ---------------------------------------------------------------------------
// Event structs
// ---------------------------------------------------------------------------

/// The dispute window was opened and is now accepting claims.
///
/// **Invariants**: `open_time <= deadline`; the window is not already open.
#[contractevent]
pub struct WindowOpened {
    #[topic]
    pub admin: Address,
    /// Ledger timestamp at which the window opened.
    pub open_time: u64,
    /// Ledger timestamp after which no new claims are accepted.
    pub deadline: u64,
}

/// The dispute window was closed (by the admin or deadline passage).
///
/// **Invariants**: emitted at most once per window; `closed_at` is the ledger
/// timestamp of the closing transaction.
#[contractevent]
pub struct WindowClosed {
    #[topic]
    pub admin: Address,
    pub closed_at: u64,
}

/// The arbiter finalised the window; no further claim decisions are possible.
///
/// **Invariants**: emitted at most once per window, after [`WindowClosed`].
#[contractevent]
pub struct WindowFinalised {
    #[topic]
    pub arbiter: Address,
    pub finalised_at: u64,
}

/// A claimant submitted a claim against a stream.
///
/// **Invariants**: `claimed_amount > 0`; `submitted_at <= deadline` of the
/// currently open window.
#[contractevent]
pub struct ClaimSubmitted {
    #[topic]
    pub stream_id: u64,
    #[topic]
    pub claimant: Address,
    pub claimed_amount: i128,
    pub submitted_at: u64,
}

/// The arbiter approved or denied a claim.
///
/// **Invariants**: `approved_amount <= claimed_amount`; `approved_amount == 0`
/// when `status` is denied.
#[contractevent]
pub struct ClaimDecided {
    #[topic]
    pub stream_id: u64,
    #[topic]
    pub arbiter: Address,
    pub status: ClaimStatus,
    pub approved_amount: i128,
    /// Free-text note from the arbiter; `None` when no note was provided.
    pub note: Option<String>,
}

/// The claimant settled an approved claim (funds transferred).
///
/// **Invariants**: `amount > 0`; emitted at most once per claim.
#[contractevent]
pub struct ClaimSettled {
    #[topic]
    pub stream_id: u64,
    #[topic]
    pub claimant: Address,
    pub amount: i128,
}

/// A keeper extended a claim entry's TTL.
///
/// **Invariants**: `extended_to_ledgers` is the new TTL in ledgers and must be
/// greater than the previous TTL.
#[contractevent]
pub struct ClaimTtlExtended {
    #[topic]
    pub stream_id: u64,
    pub extended_to_ledgers: u32,
}

// ---------------------------------------------------------------------------
// Emission helpers
// ---------------------------------------------------------------------------

/// Emits a [`WindowOpened`] event.
///
/// # Parameters
/// * `env` — the contract environment used to publish the event.
/// * `admin` — the admin address that opened the window (topic).
/// * `open_time` — ledger timestamp at which the window opened.
/// * `deadline` — ledger timestamp after which no new claims are accepted.
///
/// # Preconditions
/// * The caller has already verified `admin.require_auth()`.
/// * No window is currently open.
/// * `open_time <= deadline`.
///
/// # Errors
/// This helper is infallible and returns `()`; it performs no authorization
/// or state validation.  Callers must enforce the preconditions above and
/// surface their own errors before calling it.
pub fn window_opened(env: &Env, admin: &Address, open_time: u64, deadline: u64) {
    WindowOpened {
        admin: admin.clone(),
        open_time,
        deadline,
    }
    .publish(env);
}

/// Emits a [`WindowClosed`] event.
///
/// # Parameters
/// * `env` — the contract environment used to publish the event.
/// * `admin` — the admin address that closed the window (topic).
/// * `closed_at` — ledger timestamp at which the window closed.
///
/// # Preconditions
/// * The caller has already verified `admin.require_auth()`.
/// * A window is currently open and has not yet been closed.
///
/// # Errors
/// This helper is infallible and returns `()`; it performs no authorization
/// or state validation.  Callers must enforce the preconditions above and
/// surface their own errors before calling it.
pub fn window_closed(env: &Env, admin: &Address, closed_at: u64) {
    WindowClosed {
        admin: admin.clone(),
        closed_at,
    }
    .publish(env);
}

/// Emits a [`WindowFinalised`] event.
///
/// # Parameters
/// * `env` — the contract environment used to publish the event.
/// * `arbiter` — the arbiter address that finalised the window (topic).
/// * `finalised_at` — ledger timestamp at which the window was finalised.
///
/// # Preconditions
/// * The caller has already verified `arbiter.require_auth()`.
/// * The window has been closed and is not already finalised.
///
/// # Errors
/// This helper is infallible and returns `()`; it performs no authorization
/// or state validation.  Callers must enforce the preconditions above and
/// surface their own errors before calling it.
pub fn window_finalised(env: &Env, arbiter: &Address, finalised_at: u64) {
    WindowFinalised {
        arbiter: arbiter.clone(),
        finalised_at,
    }
    .publish(env);
}

/// Emits a [`ClaimSubmitted`] event.
///
/// # Parameters
/// * `env` — the contract environment used to publish the event.
/// * `stream_id` — the stream the claim targets (topic).
/// * `claimant` — the address submitting the claim (topic).
/// * `claimed_amount` — the amount claimed; must be strictly positive.
/// * `submitted_at` — ledger timestamp of submission.
///
/// # Preconditions
/// * The caller has already verified `claimant.require_auth()`.
/// * A window is open and `submitted_at <= deadline`.
/// * `claimed_amount > 0` and the claimant has not already claimed this stream.
///
/// # Errors
/// This helper is infallible and returns `()`; it performs no authorization
/// or state validation.  Callers must enforce the preconditions above and
/// surface their own errors before calling it.
pub fn claim_submitted(
    env: &Env,
    stream_id: u64,
    claimant: &Address,
    claimed_amount: i128,
    submitted_at: u64,
) {
    ClaimSubmitted {
        stream_id,
        claimant: claimant.clone(),
        claimed_amount,
        submitted_at,
    }
    .publish(env);
}

/// Emits a [`ClaimDecided`] event.
///
/// # Parameters
/// * `env` — the contract environment used to publish the event.
/// * `stream_id` — the stream the claim targets (topic).
/// * `arbiter` — the arbiter address making the decision (topic).
/// * `status` — the resulting [`ClaimStatus`].
/// * `approved_amount` — the approved amount; `0` when denied.
/// * `note` — optional free-text note from the arbiter.
///
/// # Preconditions
/// * The caller has already verified `arbiter.require_auth()`.
/// * The claim exists and is still pending; the window is not finalised.
/// * `approved_amount <= claimed_amount`.
///
/// # Errors
/// This helper is infallible and returns `()`; it performs no authorization
/// or state validation.  Callers must enforce the preconditions above and
/// surface their own errors before calling it.
pub fn claim_decided(
    env: &Env,
    stream_id: u64,
    arbiter: &Address,
    status: ClaimStatus,
    approved_amount: i128,
    note: Option<soroban_sdk::String>,
) {
    ClaimDecided {
        stream_id,
        arbiter: arbiter.clone(),
        status,
        approved_amount,
        note,
    }
    .publish(env);
}

/// Emits a [`ClaimSettled`] event.
///
/// # Parameters
/// * `env` — the contract environment used to publish the event.
/// * `stream_id` — the stream the claim targets (topic).
/// * `claimant` — the claimant receiving funds (topic).
/// * `amount` — the amount transferred; must be strictly positive.
///
/// # Preconditions
/// * The caller has already verified `claimant.require_auth()`.
/// * The claim is approved and not yet settled.
/// * `amount > 0`.
///
/// # Errors
/// This helper is infallible and returns `()`.  As a defensive guard, when
/// `amount == 0` the event is **not** emitted and the function returns early;
/// callers should treat a zero amount as an invalid settlement and reject it
/// before calling this helper.
pub fn claim_settled(env: &Env, stream_id: u64, claimant: &Address, amount: i128) {
    if amount == 0 {
        return;
    }
    ClaimSettled {
        stream_id,
        claimant: claimant.clone(),
        amount,
    }
    .publish(env);
}

/// Emits a [`ClaimTtlExtended`] event.
///
/// # Parameters
/// * `env` — the contract environment used to publish the event.
/// * `stream_id` — the stream whose claim entry TTL was extended (topic).
/// * `extended_to_ledgers` — the new TTL, in ledgers.
///
/// # Preconditions
/// * The caller has verified the keeper is authorized to extend the TTL.
/// * `extended_to_ledgers` is greater than the entry's previous TTL.
///
/// # Errors
/// This helper is infallible and returns `()`; it performs no authorization
/// or state validation.  Callers must enforce the preconditions above and
/// surface their own errors before calling it.
pub fn claim_ttl_extended(env: &Env, stream_id: u64, extended_to_ledgers: u32) {
    ClaimTtlExtended {
        stream_id,
        extended_to_ledgers,
    }
    .publish(env);
}
