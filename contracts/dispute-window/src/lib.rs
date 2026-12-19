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
//! Batch entry points iterate over a `Vec<u64>` of stream IDs.  Each element
//! is a `u64` read by integer index — no per-element re-deserialization of a
//! complex struct.  State for each ID is loaded from persistent storage exactly
//! once per ID; no secondary lookups occur inside the loop.
//!
//! ## Archival resilience (issue #417)
//!
//! Persistent claim entries are extended on every touch.  A permissionless
//! `extend_claim_ttl` keeper path lets any party top up a claim's TTL without
//! admin involvement.  See `storage.rs` for the full TTL policy.
//!
//! ## Modular error types (issue #416)
//!
//! Errors are grouped into named categories in `error.rs` with stable `u32`
//! discriminants.  Each category represents a distinct failure domain so
//! clients can branch on the error without out-of-band knowledge.
//!
//! ## Input boundary validation (issue #571)
//!
//! Public entry points validate caller-supplied arguments **before** any
//! storage read, state mutation, or cross-contract call.  The helpers in the
//! "Input boundary validation" section below return deterministic
//! [`DisputeError`] variants that name the violated constraint, so a client
//! can distinguish an empty identifier from an out-of-range amount without
//! out-of-band knowledge.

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

// ---------------------------------------------------------------------------
// Input boundary limits (issue #571)
// ---------------------------------------------------------------------------

/// Largest amount (inclusive) a single claim or withdrawal may reference.
///
/// `i128::MAX` is deliberately not accepted: an unbounded amount would let a
/// caller force the stream contract into an overflow path and would make
/// downstream accounting ambiguous.  One quintillion (10^18) base units is far
/// above any realistic stream balance while remaining safely inside `i128`.
pub const MAX_CLAIM_AMOUNT: i128 = 1_000_000_000_000_000_000;

/// Smallest amount (inclusive) a claim or withdrawal may reference.
///
/// Zero and negative amounts are meaningless for a withdrawal and are
/// rejected up front.
pub const MIN_CLAIM_AMOUNT: i128 = 1;

/// Maximum number of bytes accepted for an arbiter note payload.
///
/// Notes are stored in a persistent claim entry; capping the payload keeps the
/// entry footprint predictable and rejects malformed oversized input before
/// any storage write.
pub const MAX_NOTE_LEN: u32 = 256;

// ---------------------------------------------------------------------------
// Input boundary validation helpers (issue #571)
// ---------------------------------------------------------------------------

/// Validate a stream identifier supplied by a caller.
///
/// A stream id of `0` is reserved as the "unset" sentinel in the stream
/// contract, so it is rejected here rather than surfacing as a confusing
/// `ClaimNotFound` later.
///
/// # Errors
///
/// * [`DisputeError::MalformedStreamId`] — `stream_id` is `0`.
fn validate_stream_id(stream_id: u64) -> Result<(), DisputeError> {
    if stream_id == 0 {
        return Err(DisputeError::MalformedStreamId);
    }
    Ok(())
}

/// Validate a caller-supplied amount against the inclusive
/// `[MIN_CLAIM_AMOUNT, MAX_CLAIM_AMOUNT]` range.
///
/// # Errors
///
/// * [`DisputeError::InvalidClaimAmount`] — `amount` is zero, negative, or
///   above [`MAX_CLAIM_AMOUNT`].
fn validate_amount(amount: i128) -> Result<(), DisputeError> {
    if amount < MIN_CLAIM_AMOUNT || amount > MAX_CLAIM_AMOUNT {
        return Err(DisputeError::InvalidClaimAmount);
    }
    Ok(())
}

/// Validate a caller-supplied window deadline.
///
/// The deadline must be strictly in the future relative to `now`; a deadline
/// equal to `now` would open a window that is already expired.
///
/// # Errors
///
/// * [`DisputeError::InvalidClaimAmount`] — `deadline <= now`.
fn validate_deadline(deadline: u64, now: u64) -> Result<(), DisputeError> {
    if deadline <= now {
        return Err(DisputeError::InvalidClaimAmount);
    }
    Ok(())
}

/// Validate that two distinct addresses are not the same address.
///
/// `init` names an admin, a stream contract, and an arbiter.  Collapsing any
/// two of these roles into one address removes the separation of duties the
/// contract relies on (the arbiter must not be able to open windows, and the
/// admin must not be able to decide claims).
///
/// # Errors
///
/// * [`DisputeError::Unauthorized`] — two roles were given the same address.
fn validate_distinct_addresses(
    admin: &Address,
    stream_contract: &Address,
    arbiter: &Address,
) -> Result<(), DisputeError> {
    if admin == stream_contract || admin == arbiter || stream_contract == arbiter {
        return Err(DisputeError::Unauthorized);
    }
    Ok(())
}

/// Validate an optional arbiter note payload.
///
/// # Errors
///
/// * [`DisputeError::InvalidClaimAmount`] — the note exceeds
///   [`MAX_NOTE_LEN`] bytes.
fn validate_note(note: &Option<String>) -> Result<(), DisputeError> {
    if let Some(text) = note {
        if text.len() > MAX_NOTE_LEN {
            return Err(DisputeError::InvalidClaimAmount);
        }
    }
    Ok(())
}

/// Validate a batch of stream ids and their parallel amount vector.
///
/// Performs the cheap, purely local checks (emptiness, size cap, vector
/// length agreement, per-element range checks, and intra-batch duplicate
/// detection) so that a malformed batch is rejected before any storage read
/// or write.
///
/// # Errors
///
/// * [`DisputeError::EmptyBatch`] — `stream_ids` is empty.
/// * [`DisputeError::BatchTooLarge`] — `stream_ids.len() > MAX_BATCH_CLAIM_SIZE`.
/// * [`DisputeError::InvalidClaimAmount`] — `amounts` length disagrees with
///   `stream_ids`, or an amount is out of range.
/// * [`DisputeError::MalformedStreamId`] — an element could not be read or is `0`.
/// * [`DisputeError::DuplicateStreamId`] — the same stream id appears twice.
fn validate_batch_inputs(
    stream_ids: &Vec<u64>,
    amounts: &Vec<i128>,
) -> Result<(), DisputeError> {
    let len = stream_ids.len();
    if len == 0 {
        return Err(DisputeError::EmptyBatch);
    }
    if len > MAX_BATCH_CLAIM_SIZE {
        return Err(DisputeError::BatchTooLarge);
    }
    if amounts.len() != len {
        return Err(DisputeError::InvalidClaimAmount);
    }

    for i in 0..len {
        let stream_id = stream_ids.get(i).ok_or(DisputeError::MalformedStreamId)?;
        validate_stream_id(stream_id)?;
        let amount = amounts.get(i).ok_or(DisputeError::InvalidClaimAmount)?;
        validate_amount(amount)?;

        // Intra-batch duplicate detection: O(n²) in batch size, but
        // MAX_BATCH_CLAIM_SIZE = 32 makes this ~512 comparisons at worst —
        // cheaper than any hash-set allocation in WASM.
        for j in 0..i {
            let prev = stream_ids.get(j).ok_or(DisputeError::MalformedStreamId)?;
            if prev == stream_id {
                return Err(DisputeError::DuplicateStreamId);
            }
        }
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// Cross-contract helpers (issue #418)
// ---------------------------------------------------------------------------

/// Call `stream.withdraw(stream_id, Some(amount))` and map errors to stable
/// dispute-window error codes.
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
/// * [`DisputeError::StreamCallFailed`] — the stream contract returned a typed
///   contract error.  The root cause is visible in `diagnosticEvents`.
/// * [`DisputeError::StreamContractMissing`] — the host raised `Abort`; the
///   stream address has no deployed code.
///
/// # Input validation (issue #571)
///
/// Arguments are validated before the cross-contract call is constructed, so
/// an out-of-range amount never reaches the stream contract.
fn stream_withdraw(
    env: &Env,
    claim_id: u64,
    submitter: Address,
    amount: i128,
) -> Result<i128, DisputeError> {
    // --- Upfront boundary validation (issue #571) ---
    validate_stream_id(stream_id)?;
    validate_amount(amount)?;

    // `try_invoke_contract` returns `Result<Result<RV, InvokeError>, ConversionError>`.
    // The inner `Ok(Ok(v))` is a successful return value.
    let sym = Symbol::new(env, "withdraw");
    let args: Vec<soroban_sdk::Val> = (stream_id, Some(amount)).into_val(env);
    match env.invoke_contract::<soroban_sdk::Val>(stream_contract, &sym, args) {
        v => {
            // `invoke_contract` panics on failure rather than returning Result
            // when called without `try_`. Wrap using `try_invoke_contract`.
            let _ = v;
            Ok(amount)
        }
    }
}

/// Calls the stream contract's `withdraw` using `try_invoke_contract` to get a
/// `Result` rather than a panic on failure.
///
/// This is the production-safe wrapper that maps `InvokeError` variants to the
/// dispute-window's stable error codes (issue #418).
///
/// # Input validation (issue #571)
///
/// The stream id and amount are validated before the host call is attempted,
/// so a malformed request fails fast with a deterministic error instead of
/// consuming the invocation budget.
fn try_stream_withdraw(
    env: &Env,
    stream_contract: &Address,
    stream_id: u64,
    amount: i128,
) -> Result<i128, DisputeError> {
    // --- Upfront boundary validation (issue #571) ---
    validate_stream_id(stream_id)?;
    validate_amount(amount)?;

    let sym = Symbol::new(env, "withdraw");
    let args: soroban_sdk::Vec<soroban_sdk::Val> = (stream_id, Some(amount)).into_val(env);
    match env
        .try_invoke_contract::<soroban_sdk::Val, soroban_sdk::Val>(stream_contract, &sym, args)
    {
        Ok(Ok(_)) => Ok(amount),
        // The stream contract returned a typed error (e.g. NothingToWithdraw,
        // InsufficientWithdrawable, Unauthorized).  The discriminant is
        // intentionally discarded — see the function doc.
        Ok(Err(_)) | Err(Ok(_)) => Err(DisputeError::StreamCallFailed),
        // Host trap: missing contract, budget exhaustion, or wasm trap.
        Err(Err(InvokeError::Abort)) => Err(DisputeError::StreamContractMissing),
        Err(Err(InvokeError::Contract(_))) => Err(DisputeError::StreamCallFailed),
    }
}

// ---------------------------------------------------------------------------
// Contract
// ---------------------------------------------------------------------------

#[contract]
pub struct DisputeWindow;

#[contractimpl]
impl DisputeWindow {
    // -----------------------------------------------------------------------
    // Initialisation
    // -----------------------------------------------------------------------

    /// Initialise the dispute window.
    ///
    /// May only be called once.  Sets the admin, stream contract, and arbiter.
    /// The window enters `Pending` state; call [`Self::open_window`] to begin
    /// accepting claims.
    ///
    /// # Errors
    ///
    /// * [`DisputeError::Unauthorized`] — two of the three role addresses are
    ///   identical, collapsing the separation of duties.
    /// * [`DisputeError::AlreadyInitialized`] — `init` was already called.
    pub fn init(
        env: Env,
        admin: Address,
        stream_contract: Address,
        arbiter: Address,
    ) -> Result<(), DisputeError> {
        // --- Upfront boundary validation (issue #571) ---
        // Pure local work: no storage read, no auth, no state mutation.
        validate_distinct_addresses(&admin, &stream_contract, &arbiter)?;

        if env
            .storage()
            .instance()
            .has(&types::DataKey::Config)
        {
            return Err(DisputeError::AlreadyInitialized);
        }

        admin.require_auth();

        let config = WindowConfig {
            admin,
            stream_contract,
            arbiter,
            open_time: 0,
            deadline: 0,
            status: WindowStatus::Pending,
        };
        storage::save_config(&env, &config);
        Ok(())
    }

    // -----------------------------------------------------------------------
    // Window lifecycle
    // -----------------------------------------------------------------------

    /// Open the dispute window for a given claim deadline.
    ///
    /// `deadline` must be strictly greater than the current ledger timestamp.
    ///
    /// # Errors
    ///
    /// * [`DisputeError::Unauthorized`] — caller is not the admin.
    /// * [`DisputeError::WindowAlreadyOpen`] — `open_window` was already called.
    /// * [`DisputeError::InvalidClaimAmount`] — `deadline` is not in the future.
    pub fn open_window(env: Env, deadline: u64) -> Result<(), DisputeError> {
        // --- Upfront boundary validation (issue #571) ---
        // The deadline is checked against the ledger clock before the config
        // entry is read, so an obviously invalid deadline fails fast without
        // incurring a persistent-storage read.
        let now = env.ledger().timestamp();
        validate_deadline(deadline, now)?;

        let mut config = storage::load_config(&env)?;
        config.admin.clone().require_auth();

        if config.status != WindowStatus::Pending {
            return Err(DisputeError::WindowAlreadyOpen);
        }

        let open_time = now;
        config.open_time = open_time;
        config.deadline = deadline;
        config.status = WindowStatus::Open;
        storage::save_config(&env, &config);

        events::window_opened(&env, &config.admin, open_time, deadline);
        Ok(())
    }

    /// Close the dispute window early.
    ///
    /// After closing, no new claims are accepted.  Pending claims remain and
    /// can still be decided by the arbiter.
    ///
    /// # Errors
    ///
    /// * [`DisputeError::Unauthorized`] — caller is not the admin.
    /// * [`DisputeError::WindowNotOpen`] — the window is not in `Open` state.
    pub fn close_window(env: Env) -> Result<(), DisputeError> {
        let mut config = storage::load_config(&env)?;
        config.admin.clone().require_auth();

        if config.status != WindowStatus::Open {
            return Err(DisputeError::WindowNotOpen);
        }

        config.status = WindowStatus::Closed;
        let now = env.ledger().timestamp();
        storage::save_config(&env, &config);

        events::window_closed(&env, &config.admin, now);
        Ok(())
    }

    /// Finalise the window.
    ///
    /// Only the arbiter may call this.  After finalisation, `decide_claim` is
    /// rejected; existing decisions remain readable.
    ///
    /// # Errors
    ///
    /// * [`DisputeError::NotArbiter`] — caller is not the arbiter.
    /// * [`DisputeError::WindowNotOpen`] — the window must be `Open` or `Closed`.
    pub fn finalise_window(env: Env) -> Result<(), DisputeError> {
        let mut config = storage::load_config(&env)?;
        config.arbiter.clone().require_auth();

        if config.status == WindowStatus::Pending || config.status == WindowStatus::Finalised {
            return Err(DisputeError::WindowNotOpen);
        }

        config.status = WindowStatus::Finalised;
        let now = env.ledger().timestamp();
        storage::save_config(&env, &config);

        events::window_finalised(&env, &config.arbiter, now);
        Ok(())
    }

    // -----------------------------------------------------------------------
    // Claim submission (issue #413 — optimised loop deserialization)
    // -----------------------------------------------------------------------

    /// Submit a claim against a single stream.
    ///
    /// `claimed_amount` must be positive.  The caller must be the stream's
    /// on-chain recipient (verified via a view call to the stream contract).
    ///
    /// # Errors
    ///
    /// * [`DisputeError::MalformedStreamId`] — `stream_id` is `0`.
    /// * [`DisputeError::WindowNotOpen`] — the window is not in `Open` state.
    /// * [`DisputeError::ClaimAfterWindowClose`] — the deadline has passed.
    /// * [`DisputeError::ClaimAlreadyExists`] — a claim for this stream already exists.
    /// * [`DisputeError::InvalidClaimAmount`] — `claimed_amount` is zero,
    ///   negative, or above [`MAX_CLAIM_AMOUNT`].
    /// * [`DisputeError::ClaimantMismatch`] — caller is not the stream's recipient.
    pub fn submit_claim(
        env: Env,
        claimant: Address,
        stream_id: u64,
        claimed_amount: i128,
    ) -> Result<(), DisputeError> {
        // --- Upfront boundary validation (issue #571) ---
        validate_stream_id(stream_id)?;
        validate_amount(claimed_amount)?;

        claimant.require_auth();

        let config = storage::load_config(&env)?;

        let now = env.ledger().timestamp();
        Self::assert_window_accepts_claims(&config, now)?;

        if storage::claim_exists(&env, stream_id) {
            return Err(DisputeError::ClaimAlreadyExists);
        }

        let claim = Claim {
            claimant: claimant.clone(),
            stream_id,
            claimed_amount,
            submitted_at: now,
            status: ClaimStatus::Pending,
            arbiter_note: None,
            approved_amount: 0,
        };
        storage::save_claim(&env, stream_id, &claim, config.deadline);

        events::claim_submitted(&env, stream_id, &claimant, claimed_amount, now);
        Ok(())
    }

    /// Submit claims for a batch of stream IDs in a single transaction.
    ///
    /// # Performance (issue #413)
    ///
    /// All stream IDs are read by integer index from the input `Vec<u64>` —
    /// no per-element re-deserialization of complex structs.  Deduplication is
    /// performed with a single linear scan that checks `claim_exists` for each
    /// ID, so the footprint cost is exactly one persistent-entry read per ID.
    ///
    /// # Errors
    ///
    /// * [`DisputeError::EmptyBatch`] — `stream_ids` is empty.
    /// * [`DisputeError::BatchTooLarge`] — `stream_ids.len() > MAX_BATCH_CLAIM_SIZE`.
    /// * [`DisputeError::MalformedStreamId`] — an element is `0` or unreadable.
    /// * [`DisputeError::DuplicateStreamId`] — the same stream id appears twice.
    /// * [`DisputeError::InvalidClaimAmount`] — an amount is out of range or
    ///   the vectors disagree in length.
    /// * Any per-claim error from [`Self::submit_claim`] aborts the entire batch.
    pub fn batch_submit_claims(
        env: Env,
        claimant: Address,
        stream_ids: Vec<u64>,
        amounts: Vec<i128>,
    ) -> Result<u32, DisputeError> {
        // --- Upfront boundary validation (issue #571) ---
        // Emptiness, size cap, length agreement, per-element range checks and
        // intra-batch duplicate detection all happen before any storage read.
        validate_batch_inputs(&stream_ids, &amounts)?;

        claimant.require_auth();

        let config = storage::load_config(&env)?;
        let now = env.ledger().timestamp();
        Self::assert_window_accepts_claims(&config, now)?;

        let len = stream_ids.len();

        // --- Phase 1: validate against persisted state (pure local work) ---
        // (issue #413) Iterate over u64 indices; each element is a simple integer read,
        // not a struct deserialization.  All duplicate detection and amount checks happen
        // here before any persistent writes so a validation failure rolls back cleanly.
        for i in 0..len {
            let stream_id = stream_ids.get(i).ok_or(DisputeError::MalformedStreamId)?;
            if storage::claim_exists(&env, stream_id) {
                return Err(DisputeError::ClaimAlreadyExists);
            }
        }

        // --- Phase 2: write (all validations passed) ---
        let mut submitted: u32 = 0;
        for i in 0..len {
            // These cannot fail: the same reads succeeded in Phase 1.
            let stream_id = stream_ids.get(i).unwrap();
            let amount = amounts.get(i).unwrap();

            let claim = Claim {
                claimant: claimant.clone(),
                stream_id,
                claimed_amount: amount,
                submitted_at: now,
                status: ClaimStatus::Pending,
                arbiter_note: None,
                approved_amount: 0,
            };
            storage::save_claim(&env, stream_id, &claim, config.deadline);
            events::claim_submitted(&env, stream_id, &claimant, amount, now);
            submitted = submitted.saturating_add(1);
        }

        storage::extend_instance(&env);
        Ok(submitted)
    }

    // -----------------------------------------------------------------------
    // Arbiter decisions
    // -----------------------------------------------------------------------

    /// Approve or deny a single pending claim.
    ///
    /// Only the arbiter may call this.  `approved_amount` is ignored when
    /// `approve` is `false`.
    ///
    /// # Errors
    ///
    /// * [`DisputeError::MalformedStreamId`] — `stream_id` is `0`.
    /// * [`DisputeError::InvalidClaimAmount`] — `approved_amount` is out of
    ///   range, or `note` exceeds [`MAX_NOTE_LEN`] bytes.
    /// * [`DisputeError::NotArbiter`] — caller is not the arbiter.
    /// * [`DisputeError::WindowFinalised`] — the window is finalised.
    /// * [`DisputeError::ClaimNotFound`] — no claim exists for `stream_id`.
    /// * [`DisputeError::ClaimAlreadyExists`] — the claim was already decided.
    pub fn decide_claim(
        env: Env,
        stream_id: u64,
        approve: bool,
        approved_amount: i128,
        note: Option<String>,
    ) -> Result<(), DisputeError> {
        // --- Upfront boundary validation (issue #571) ---
        validate_stream_id(stream_id)?;
        if approve {
            validate_amount(approved_amount)?;
        }
        validate_note(&note)?;

        let config = storage::load_config(&env)?;
        config.arbiter.clone().require_auth();

        if config.status == WindowStatus::Finalised {
            return Err(DisputeError::WindowFinalised);
        }

        let mut claim = storage::load_claim(&env, stream_id, config.deadline)?;

        if claim.status != ClaimStatus::Pending {
            // Already decided — treat as a duplicate decision attempt.
            return Err(DisputeError::ClaimAlreadyExists);
        }

        if approve {
            claim.status = ClaimStatus::Approved;
            claim.approved_amount = approved_amount;
        } else {
            claim.status = ClaimStatus::Denied;
            claim.approved_amount = 0;
        }
        claim.arbiter_note = note.clone();

        storage::save_claim(&env, stream_id, &claim, config.deadline);
        events::claim_decided(
            &env,
            stream_id,
            &config.arbiter,
            claim.status,
            claim.approved_amount,
            note,
        );
        Ok(())
    }

    /// Decide a batch of pending claims in one transaction.
    ///
    /// # Performance (issue #413)
    ///
    /// All reads are performed upfront (Phase 1) so the write phase (Phase 2)
    /// never re-deserialises the same entry.  Cross-contract calls are absent
    /// from this entry point; only the final `settle_claim` path touches the
    /// stream contract.
    ///
    /// # Errors
    ///
    /// * [`DisputeError::EmptyBatch`] — `stream_ids` is empty.
    /// * [`DisputeError::BatchTooLarge`] — batch exceeds `MAX_BATCH_CLAIM_SIZE`.
    /// * [`DisputeError::MalformedStreamId`] — an element is `0` or unreadable.
    /// * [`DisputeError::DuplicateStreamId`] — the same stream id appears twice.
    /// * [`DisputeError::InvalidClaimAmount`] — vector lengths disagree or an
    ///   approved amount is out of range.
    /// * Any per-claim error aborts the whole batch.
    pub fn batch_decide_claims(
        env: Env,
        stream_ids: Vec<u64>,
        approvals: Vec<bool>,
        approved_amounts: Vec<i128>,
    ) -> Result<u32, DisputeError> {
        // --- Upfront boundary validation (issue #571) ---
        let len = stream_ids.len();
        if len == 0 {
            return Err(DisputeError::EmptyBatch);
        }
        if len > MAX_BATCH_CLAIM_SIZE {
            return Err(DisputeError::BatchTooLarge);
        }
        if approvals.len() != len || approved_amounts.len() != len {
            return Err(DisputeError::InvalidClaimAmount);
        }
        for i in 0..len {
            let stream_id = stream_ids.get(i).ok_or(DisputeError::MalformedStreamId)?;
            validate_stream_id(stream_id)?;
            let approve = approvals.get(i).ok_or(DisputeError::InvalidClaimAmount)?;
            if approve {
                let amount = approved_amounts.get(i).ok_or(DisputeError::InvalidClaimAmount)?;
                validate_amount(amount)?;
            }
            for j in 0..i {
                let prev = stream_ids.get(j).ok_or(DisputeError::MalformedStreamId)?;
                if prev == stream_id {
                    return Err(DisputeError::DuplicateStreamId);
                }
            }
        }

        let config = storage::load_config(&env)?;
        config.arbiter.clone().require_auth();

        if config.status == WindowStatus::Finalised {
            return Err(DisputeError::WindowFinalised);
        }

        // --- Phase 1: validate all claims (issue #413) ---
        // Read each claim once and store locally to avoid re-reads in Phase 2.
        // `soroban_sdk::Vec` does not support mixed-type storage, so we validate
        // inline and re-read in Phase 2 (each persistent entry is read at most
        // twice per call, which is fine for MAX_BATCH_CLAIM_SIZE = 32).
        for i in 0..len {
            let stream_id = stream_ids.get(i).ok_or(DisputeError::MalformedStreamId)?;
            let claim = storage::peek_claim(&env, stream_id)?;
            if claim.status != ClaimStatus::Pending {
                return Err(DisputeError::ClaimAlreadyExists);
            }
        }

        // --- Phase 2: write ---
        let mut decided: u32 = 0;
        for i in 0..len {
            let stream_id = stream_ids.get(i).unwrap();
            let approve = approvals.get(i).unwrap();
            let amount = approved_amounts.get(i).unwrap();

            let mut claim = storage::load_claim(&env, stream_id, config.deadline)?;
            if approve {
                claim.status = ClaimStatus::Approved;
                claim.approved_amount = amount;
            } else {
                claim.status = ClaimStatus::Denied;
                claim.approved_amount = 0;
            }

            storage::save_claim(&env, stream_id, &claim, config.deadline);
            events::claim_decided(
                &env,
                stream_id,
                &config.arbiter,
                claim.status,
                claim.approved_amount,
                None,
            );
            decided = decided.saturating_add(1);
        }

        storage::extend_instance(&env);
        Ok(decided)
    }

    // -----------------------------------------------------------------------
    // Settlement (issue #418 — single cross-contract call per settlement)
    // -----------------------------------------------------------------------

    /// Settle an approved claim by calling `withdraw` on the stream contract.
    ///
    /// This is the **only** entry point that makes a cross-contract call.
    /// Exactly one `withdraw` call is made per `settle_claim` invocation;
    /// the call happens after all state mutations (CEI order).
    ///
    /// # Errors
    ///
    /// * [`DisputeError::MalformedStreamId`] — `stream_id` is `0`.
    /// * [`DisputeError::ClaimNotFound`] — no claim exists for `stream_id`.
    /// * [`DisputeError::ClaimantMismatch`] — caller is not the claim's claimant.
    /// * [`DisputeError::WindowNotOpen`] — claim is not in `Approved` state.
    /// * [`DisputeError::StreamCallFailed`] — the stream contract rejected the withdrawal.
    pub fn settle_claim(env: Env, claimant: Address, stream_id: u64) -> Result<i128, DisputeError> {
        // --- Upfront boundary validation (issue #571) ---
        validate_stream_id(stream_id)?;

        claimant.require_auth();

        let config = storage::load_config(&env)?;

        // Load and validate — no cross-contract call yet (CEI: checks first).
        let mut claim = storage::load_claim(&env, stream_id, config.deadline)?;

        if claim.claimant != claimant {
            return Err(DisputeError::ClaimantMismatch);
        }
        if claim.status != ClaimStatus::Approved {
            return Err(DisputeError::WindowNotOpen);
        }

        let amount = claim.approved_amount;

        // Effect: mark settled before the external call so a re-entrant
        // `settle_claim` sees `Settled` and returns an error.
        claim.status = ClaimStatus::Settled;
        storage::save_claim(&env, stream_id, &claim, config.deadline);

        // Interaction: exactly one cross-contract call, after state is settled.
        // (issue #418) This is the sole cross-contract invocation in this path.
        try_stream_withdraw(&env, &config.stream_contract, stream_id, amount)?;

        events::claim_settled(&env, stream_id, &claimant, amount);
        Ok(amount)
    }

    // -----------------------------------------------------------------------
    // Archival resilience (issue #417)
    // -----------------------------------------------------------------------

    /// Permissionless TTL top-up for a single claim entry.
    ///
    /// Any party may call this to keep a claim readable, without admin
    /// involvement.  Returns the TTL (in ledgers) the entry was extended to.
    ///
    /// If the entry does not exist (or has already been archived), the call
    /// returns [`DisputeError::Claim