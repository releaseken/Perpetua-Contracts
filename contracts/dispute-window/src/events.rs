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
//! 1. [`window_opened`] — admin opens the window with a claim deadline.
//! 2. [`claim_submitted`] — claimants submit claims before the deadline.
//! 3. [`claim_decided`] — the arbiter approves or denies each claim.
//! 4. [`claim_settled`] — an approved claim is settled (funds transferred).
//! 5. [`window_closed`] — the window is closed by the admin or deadline.
//! 6. [`window_finalised`] — the arbiter finalises the window; no further
//!    decisions are possible.
//!
//! [`claim_ttl_extended`] may be emitted at any point by a keeper to extend a
//! claim entry's TTL.
//!
//! # Usage example
//!
//! ```ignore
//! // Inside a contract entry point, after validating authorization and state:
//! events::window_opened(&env, &admin, env.ledger().timestamp(), deadline);
//! events::claim_submitted(&env, stream_id, &claimant, amount, env.ledger().timestamp());
//! ```
//!
//! # Error semantics
//!
//! The emission helpers in this module are infallible: they never panic and
//! never return a `Result`.  All validation (authorization, state transitions,
//! deadline checks, amount bounds) is the caller's responsibility and must be
//! performed *before* invoking an emitter.  Emitting an event does not itself
//! mutate contract state.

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
/// Emitted once per window by [`window_opened`].  `admin` is a topic so
/// indexers can filter by the opening authority.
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
/// Emitted once per window by [`window_closed`].  `admin` is a topic.
#[contractevent]
pub struct WindowClosed {
    #[topic]
    pub admin: Address,
    pub closed_at: u64,
}

/// The arbiter finalised the window; no further claim decisions are possible.
///
/// Emitted once per window by [`window_finalised`].  `arbiter` is a topic.
#[contractevent]
pub struct WindowFinalised {
    #[topic]
    pub arbiter: Address,
    pub finalised_at: u64,
}

/// A claimant submitted a claim against a stream.
///
/// Emitted by [`claim_submitted`].  Both `stream_id` and `claimant` are topics
/// so indexers can filter by stream and by claimant.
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
/// Emitted by [`claim_decided`].  `stream_id` and `arbiter` are topics.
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
/// Emitted by [`claim_settled`].  `stream_id` and `claimant` are topics.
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
/// Emitted by [`claim_ttl_extended`].  `stream_id` is a topic.
#[contractevent]
pub struct ClaimTtlExtended {
    #[topic]
    pub stream_id: u64,
    pub extended_to_ledgers: u32,
}

// ---------------------------------------------------------------------------
// Emission helpers
// ---------------------------------------------------------------------------

/// Emit a [`WindowOpened`] event.
///
/// # Parameters
/// * `env` — the contract environment used to publish the event.
/// * `admin` — the address that opened the window.  Must be the authorized
///   admin; the caller must have verified authorization before calling.
/// * `open_time` — ledger timestamp at which the window opened.
/// * `deadline` — ledger timestamp after which no new claims are accepted.
///   Must be greater than or equal to `open_time`.
///
/// # Preconditions
/// * The window is not already open (one `WindowOpened` per window).
/// * `admin` has been authenticated by the caller.
///
/// # Errors
/// This helper is infallible and never panics.  Invalid state or
/// authorization must be rejected by the caller before emission.
///
/// # Invariants
/// * `open_time <= deadline`.
/// * Emitted exactly once per window lifecycle.
pub fn window_opened(env: &Env, admin: &Address, open_time: u64, deadline: u64) {
    WindowOpened {
        admin: admin.clone(),
        open_time,
        deadline,
    }
    .publish(env);
}

/// Emit a [`WindowClosed`] event.
///
/// # Parameters
/// * `env` — the contract environment used to publish the event.
/// * `admin` — the address that closed the window (admin or deadline path).
/// * `closed_at` — ledger timestamp at which the window closed.
///
/// # Preconditions
/// * The window is currently open.
/// * The caller has verified the closing authority (admin) or deadline.
///
/// # Errors
/// This helper is infallible and never panics.  State validation is the
/// caller's responsibility.
///
/// # Invariants
/// * Emitted at most once per window lifecycle.
pub fn window_closed(env: &Env, admin: &Address, closed_at: u64) {
    WindowClosed {
        admin: admin.clone(),
        closed_at,
    }
    .publish(env);
}

/// Emit a [`WindowFinalised`] event.
///
/// # Parameters
/// * `env` — the contract environment used to publish the event.
/// * `arbiter` — the arbiter that finalised the window.  Must be the
///   authorized arbiter; the caller must have verified authorization.
/// * `finalised_at` — ledger timestamp at which the window was finalised.
///
/// # Preconditions
/// * The window is closed and not already finalised.
/// * `arbiter` has been authenticated by the caller.
///
/// # Errors
/// This helper is infallible and never panics.  Authorization and state
/// checks must be performed by the caller before emission.
///
/// # Invariants
/// * After finalisation no further claim decisions are possible.
/// * Emitted at most once per window lifecycle.
pub fn window_finalised(env: &Env, arbiter: &Address, finalised_at: u64) {
    WindowFinalised {
        arbiter: arbiter.clone(),
        finalised_at,
    }
    .publish(env);
}

/// Emit a [`ClaimSubmitted`] event.
///
/// # Parameters
/// * `env` — the contract environment used to publish the event.
/// * `stream_id` — the stream the claim targets.
/// * `claimant` — the address submitting the claim.  Must be the authorized
///   claimant; the caller must have verified authorization.
/// * `claimed_amount` — the amount claimed.  Must be positive and within
///   contract bounds; validated by the caller.
/// * `submitted_at` — ledger timestamp at which the claim was submitted.
///
/// # Preconditions
/// * The window is open and `submitted_at <= deadline`.
/// * `claimant` has been authenticated by the caller.
/// * `claimed_amount > 0`.
///
/// # Errors
/// This helper is infallible and never panics.  Deadline, authorization, and
/// amount validation must be performed by the caller before emission.
///
/// # Invariants
/// * Emitted once per accepted claim submission.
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

/// Emit a [`ClaimDecided`] event.
///
/// # Parameters
/// * `env` — the contract environment used to publish the event.
/// * `stream_id` — the stream the claim targets.
/// * `arbiter` — the arbiter issuing the decision.  Must be the authorized
///   arbiter; the caller must have verified authorization.
/// * `status` — the resulting [`ClaimStatus`].
/// * `approved_amount` — the approved amount (zero when denied).
/// * `note` — optional free-text note from the arbiter.
///
/// # Preconditions
/// * The window is open and not finalised.
/// * `arbiter` has been authenticated by the caller.
///
/// # Errors
/// This helper is infallible and never panics.  Authorization and state
/// checks must be performed by the caller before emission.
///
/// # Invariants
/// * Emitted once per claim decision.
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

/// Emit a [`ClaimSettled`] event.
///
/// # Parameters
/// * `env` — the contract environment used to publish the event.
/// * `stream_id` — the stream the claim targets.
/// * `claimant` — the claimant receiving the settlement.
/// * `amount` — the settled amount.  A zero amount is a no-op and emits
///   nothing.
///
/// # Preconditions
/// * The claim is approved and not yet settled.
/// * Funds transfer has been performed by the caller.
///
/// # Errors
/// This helper is infallible and never panics.  When `amount == 0` it returns
/// early without emitting an event.
///
/// # Invariants
/// * Emitted at most once per approved claim.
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

/// Emit a [`ClaimTtlExtended`] event.
///
/// # Parameters
/// * `env` — the contract environment used to publish the event.
/// * `stream_id` — the stream whose claim entry TTL was extended.
/// * `extended_to_ledgers` — the new TTL, in ledgers.
///
/// # Preconditions
/// * The claim entry exists.
/// * The caller (keeper) has been authenticated as permitted to extend TTL.
///
/// # Errors
/// This helper is infallible and never panics.  Authorization and existence
/// checks must be performed by the caller before emission.
///
/// # Invariants
/// * `extended_to_ledgers` is greater than the previous TTL.
pub fn claim_ttl_extended(env: &Env, stream_id: u64, extended_to_ledgers: u32) {
    ClaimTtlExtended {
        stream_id,
        extended_to_ledgers,
    }
    .publish(env);
}

#[cfg(test)]
mod tests {
    use super::*;
    use soroban_sdk::testutils::Events as _;
    use soroban_sdk::{vec, IntoVal, Symbol};

    fn setup() -> (Env, Address) {
        let env = Env::default();
        let addr = Address::generate(&env);
        (env, addr)
    }

    #[test]
    fn test_event_topic_names_are_unique() {
        for i in 0..EVENT_TOPIC_NAMES.len() {
            for j in (i + 1)..EVENT_TOPIC_NAMES.len() {
                assert_ne!(EVENT_TOPIC_NAMES[i], EVENT_TOPIC_NAMES[j]);
            }
        }
    }

    #[test]
    fn test_window_opened_emits_event() {
        let (env, admin) = setup();
        window_opened(&env, &admin, 100, 200);
        let events = env.events().all();
        assert_eq!(events.len(), 1);
        let (_, topics, data) = events.get(0).unwrap();
        assert_eq!(
            topics,
            vec![&env, Symbol::new(&env, "window_opened").into_val(&env), admin.into_val(&env)]
        );
        assert_eq!(data, (100u64, 200u64).into_val(&env));
    }

    #[test]
    fn test_window_opened_boundary_zero_and_max() {
        let (env, admin) = setup();
        window_opened(&env, &admin, 0, u64::MAX);
        let events = env.events().all();
        assert_eq!(events.len(), 1);
        let (_, _, data) = events.get(0).unwrap();
        assert_eq!(data, (0u64, u64::MAX).into_val(&env));
    }

    #[test]
    fn test_window_closed_emits_event() {
        let (env, admin) = setup();
        window_closed(&env, &admin, 500);
        let events = env.events().all();
        assert_eq!(events.len(), 1);
        let (_, topics, data) = events.get(0).unwrap();
        assert_eq!(
            topics,
            vec![&env, Symbol::new(&env, "window_closed").into_val(&env), admin.into_val(&env)]
        );
        assert_eq!(data, 500u64.into_val(&env));
    }

    #[test]
    fn test_window_finalised_emits_event() {
        let (env, arbiter) = setup();
        window_finalised(&env, &arbiter, 900);
        let events = env.events().all();
        assert_eq!(events.len(), 1);
        let (_, topics, data) = events.get(0).unwrap();
        assert_eq!(
            topics,
            vec![&env, Symbol::new(&env, "window_finalised").into_val(&env), arbiter.into_val(&env)]
        );
        assert_eq!(data, 900u64.into_val(&env));
    }

    #[test]
    fn test_claim_submitted_emits_event() {
        let (env, claimant) = setup();
        claim_submitted(&env, 42, &claimant, 1_000, 1234);
        let events = env.events().all();
        assert_eq!(events.len(), 1);
        let (_, topics, data) = events.get(0).unwrap();
        assert_eq!(
            topics,
            vec![
                &env,
                Symbol::new(&env, "claim_submitted").into_val(&env),
                42u64.into_val(&env),
                claimant.into_val(&env),
            ]
        );
        assert_eq!(data, (1_000i128, 1234u64).into_val(&env));
    }

    #[test]
    fn test_claim_submitted_zero_amount_and_stream() {
        let (env, claimant) = setup();
        claim_submitted(&env, 0, &claimant, 0, 0);
        let events = env.events().all();
        assert_eq!(events.len(), 1);
        let (_, _, data) = events.get(0).unwrap();
        assert_eq!(data, (0i128, 0u64).into_val(&env));
    }

    #[test]
    fn test_claim_settled_zero_amount_emits_nothing() {
        let (env, claimant) = setup();
        claim_settled(&env, 1, &claimant, 0);
        assert_eq!(env.events().all().len(), 0);
    }

    #[test]
    fn test_claim_settled_nonzero_emits_event() {
        let (env, claimant) = setup();
        claim_settled(&env, 7, &claimant, 250);
        let events = env.events().all();
        assert_eq!(events.len(), 1);
        let (_, topics, data) = events.get(0).unwrap();
        assert_eq!(
            topics,
            vec![
                &env,
                Symbol::new(&env, "claim_settled").into_val(&env),
                7u64.into_val(&env),
                claimant.into_val(&env),
            ]
        );
        assert_eq!(data, 250i128.into_val(&env));
    }

    #[test]
    fn test_claim_decided_emits_event_with_note() {
        let (env, arbiter) = setup();
        let note = String::from_str(&env, "approved");
        claim_decided(&env, 3, &arbiter, ClaimStatus::Approved, 500, Some(note.clone()));
        let events = env.events().all();
        assert_eq!(events.len(), 1);
        let (_, topics, data) = events.get(0).unwrap();
        assert_eq!(
            topics,
            vec![
                &env,
                Symbol::new(&env, "claim_decided").into_val(&env),
                3u64.into_val(&env),
                arbiter.into_val(&env),
            ]
        );
        assert_eq!(data, (ClaimStatus::Approved, 500i128, Some(note)).into_val(&env));
    }

    #[test]
    fn test_claim_decided_emits_event_without_note() {
        let (env, arbiter) = setup();
        claim_decided(&env, 4, &arbiter, ClaimStatus::Denied, 0, None);
        let events = env.events().all();
        assert_eq!(events.len(), 1);
        let (_, _, data) = events.get(0).unwrap();
        assert_eq!(data, (ClaimStatus::Denied, 0i128, Option::<String>::None).into_val(&env));
    }

    #[test]
    fn test_claim_ttl_extended_emits_event() {
        let (env, _) = setup();
        claim_ttl_extended(&env, 9, 1000);
        let events = env.events().all();
        assert_eq!(events.len(), 1);
        let (_, topics, data) = events.get(0).unwrap();
        assert_eq!(
            topics,
            vec![&env, Symbol::new(&env, "claim_ttl_extended").into_val(&env), 9u64.into_val(&env)]
        );
        assert_eq!(data, 1000u32.into_val(&env));
    }
}
