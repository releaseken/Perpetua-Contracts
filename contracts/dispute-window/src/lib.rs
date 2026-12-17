//! Dispute window contract.
//!
//! This crate exposes the dispute-window lifecycle and the event emitters used
//! to notify integrators (indexers, keepers, and UIs) about state transitions.
//!
//! # Event sequence overview
//!
//! A typical dispute lifecycle emits events in the following order:
//!
//! 1. [`window_opened`] — a new dispute window is opened for a claim.
//! 2. [`claim_submitted`] — one or more claims are submitted while the window
//!    is open.
//! 3. [`window_closed`] — the window stops accepting new claims.
//! 4. [`window_finalised`] — the window is finalised and its outcome is fixed.
//!
//! # Usage example
//!
//! ```ignore
//! // Open a window for claim `claim_id` at ledger `now`.
//! window_opened(&env, claim_id, now);
//!
//! // Record a claim submitted by `submitter`.
//! claim_submitted(&env, claim_id, submitter, amount);
//!
//! // Close and finalise the window once the deadline has passed.
//! window_closed(&env, claim_id, now);
//! window_finalised(&env, claim_id, outcome);
//! ```
//!
//! # Invariants
//!
//! - Events are emitted only by the contract itself; callers cannot forge them.
//! - A window must be opened before claims are submitted, closed, or finalised.
//! - Claims are only accepted while the window is open.
//! - A window is finalised at most once.

use soroban_sdk::{Address, Env, Symbol};

/// Emitted when a dispute window is opened.
///
/// # Parameters
/// - `env`: The Soroban environment used to publish the event.
/// - `claim_id`: Identifier of the claim the window belongs to. Must reference
///   an existing claim; callers are responsible for validating it before
///   invoking this emitter.
/// - `opened_at`: Ledger timestamp at which the window opens. Must be a valid
///   ledger timestamp (non-negative) and should not precede the claim's
///   creation time.
///
/// # Returns
/// Returns the event [`Symbol`] (`"window_opened"`) that was published.
///
/// # Errors
/// This function does not return a `Result`; it panics only if the underlying
/// environment fails to publish the event. Callers must enforce preconditions
/// (claim existence, authorization) before calling.
///
/// # Security / authorization
/// This emitter performs no authorization checks. It must only be called from
/// an authorized contract entry point after the caller has been authenticated.
///
/// # Invariants
/// - Emitting this event marks the window as open for `claim_id`.
/// - A window should be opened at most once per claim.
pub fn window_opened(env: &Env, claim_id: u64, opened_at: u64) -> Symbol {
    let topic = Symbol::new(env, "window_opened");
    env.events().publish((topic.clone(), claim_id), opened_at);
    topic
}

/// Emitted when a dispute window is closed to new claims.
///
/// # Parameters
/// - `env`: The Soroban environment used to publish the event.
/// - `claim_id`: Identifier of the claim whose window is closing. The window
///   must currently be open.
/// - `closed_at`: Ledger timestamp at which the window closes. Must be greater
///   than or equal to the window's `opened_at` timestamp.
///
/// # Returns
/// Returns the event [`Symbol`] (`"window_closed"`) that was published.
///
/// # Errors
/// This function does not return a `Result`; it panics only if the underlying
/// environment fails to publish the event. Callers must verify the window is
/// open and that the close deadline has been reached.
///
/// # Security / authorization
/// This emitter performs no authorization checks. It must only be called from
/// an authorized contract entry point.
///
/// # Invariants
/// - After this event, no further [`claim_submitted`] events are valid for
///   `claim_id`.
/// - A window should be closed at most once.
pub fn window_closed(env: &Env, claim_id: u64, closed_at: u64) -> Symbol {
    let topic = Symbol::new(env, "window_closed");
    env.events().publish((topic.clone(), claim_id), closed_at);
    topic
}

/// Emitted when a dispute window is finalised.
///
/// # Parameters
/// - `env`: The Soroban environment used to publish the event.
/// - `claim_id`: Identifier of the claim whose window is being finalised. The
///   window must have been closed first.
/// - `outcome`: Encoded outcome of the dispute resolution. Callers are
///   responsible for using a stable, documented encoding.
///
/// # Returns
/// Returns the event [`Symbol`] (`"window_finalised"`) that was published.
///
/// # Errors
/// This function does not return a `Result`; it panics only if the underlying
/// environment fails to publish the event. Callers must verify the window is
/// closed and not already finalised.
///
/// # Security / authorization
/// This emitter performs no authorization checks. It must only be called from
/// an authorized contract entry point (e.g. an admin or resolver role).
///
/// # Invariants
/// - A window is finalised at most once.
/// - Finalisation is terminal: no further window or claim events are valid for
///   `claim_id`.
pub fn window_finalised(env: &Env, claim_id: u64, outcome: u32) -> Symbol {
    let topic = Symbol::new(env, "window_finalised");
    env.events().publish((topic.clone(), claim_id), outcome);
    topic
}

/// Emitted when a claim is submitted against an open dispute window.
///
/// # Parameters
/// - `env`: The Soroban environment used to publish the event.
/// - `claim_id`: Identifier of the claim the submission targets. The window
///   for this claim must be open.
/// - `submitter`: Address of the account submitting the claim. Must be the
///   authenticated caller; callers should verify authorization before
///   emitting.
/// - `amount`: Claim amount. Must satisfy the contract's amount constraints
///   (e.g. non-zero and within configured bounds).
///
/// # Returns
/// Returns the event [`Symbol`] (`"claim_submitted"`) that was published.
///
/// # Errors
/// This function does not return a `Result`; it panics only if the underlying
/// environment fails to publish the event. Callers must enforce that the
/// window is open and that `amount` is valid.
///
/// # Security / authorization
/// This emitter performs no authorization checks. It must only be called from
/// an authorized contract entry point after `submitter` has been
/// authenticated (e.g. via `Address::require_auth`).
///
/// # Invariants
/// - Claims are only accepted while the window is open.
/// - Each submission is attributed to exactly one `submitter`.
pub fn claim_submitted(
    env: &Env,
    claim_id: u64,
    submitter: Address,
    amount: i128,
) -> Symbol {
    let topic = Symbol::new(env, "claim_submitted");
    env.events()
        .publish((topic.clone(), claim_id, submitter), amount);
    topic
}
