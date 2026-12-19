use soroban_sdk::contracterror;

/// Every failure mode in the dispute-window is a typed, ABI-stable error.
///
/// # ABI stability rule
///
/// Discriminants are part of the public ABI.  Never renumber an existing
/// variant; only append.  Off-chain clients decode the raw `u32` to map a host
/// error to a human-readable category, so renumbering silently misdirects them.
///
/// # Client observability (issue #416)
///
/// Errors are grouped into named categories below.  Each category represents a
/// distinct failure domain, so a client can determine *what went wrong* without
/// inspecting chain diagnostics:
///
/// * **Lifecycle** — preconditions on the contract or window state.
/// * **Authorization** — who may perform an action.
/// * **Claim validation** — problems with the claim payload.
/// * **State-machine** — illegal transitions given the current window status.
/// * **Cross-contract** — problems calling the stream contract.
/// * **Resource limits** — batch size and ID constraints.
/// * **Arithmetic** — overflow/underflow that should never reach production but
///   is typed rather than a host trap.
///
/// # Zero-amount policy
///
/// A claim for zero tokens is rejected with [`DisputeError::InvalidClaimAmount`]
/// rather than silently accepted or silently dropped.
///
/// # Event-emitter error semantics (issue #631)
///
/// The event emitters in `events.rs` (`window_opened`, `window_closed`,
/// `window_finalised`, `claim_submitted`) are pure publishers: they never
/// return a `Result` and never fail on their own.  Any error a caller observes
/// while emitting an event originates from the state transition that precedes
/// the emit, and is one of the variants below:
///
/// * `window_opened` — emitted only after a successful open; callers must have
///   passed the admin authorization check (`Unauthorized`) and the window must
///   not already be open (`WindowAlreadyOpen`).
/// * `window_closed` — emitted only after a successful close; the window must
///   currently be open (`WindowNotOpen`) and the caller must be the arbiter
///   (`NotArbiter`).
/// * `window_finalised` — emitted only after a successful finalise; the window
///   must be closed (`WindowNotOpen` / `WindowClosed`) and the caller must be
///   the arbiter (`NotArbiter`).
/// * `claim_submitted` — emitted only after a successful claim; the window must
///   be open (`WindowNotOpen`), the claimant must match the stream recipient
///   (`ClaimantMismatch`), the amount must be non-zero (`InvalidClaimAmount`),
///   the stream ID must be unique in the batch (`DuplicateStreamId`), and the
///   claim must not already exist (`ClaimAlreadyExists`).
///
/// # Usage example
///
/// ```ignore
/// // Integrator sequence for a dispute window lifecycle:
/// // 1. admin calls open()  -> emits window_opened
/// // 2. claimants call submit_claim() -> emits claim_submitted per claim
/// // 3. arbiter calls close() -> emits window_closed
/// // 4. arbiter calls finalise() -> emits window_finalised
/// //
/// // Match on the typed error to branch client-side:
/// match result {
///     Err(DisputeError::WindowNotOpen) => { /* window not yet open */ }
///     Err(DisputeError::ClaimAlreadyExists) => { /* duplicate claim */ }
///     _ => {}
/// }
/// ```
#[contracterror]
#[derive(Copy, Clone, Debug, Eq, PartialEq, PartialOrd, Ord)]
#[repr(u32)]
pub enum DisputeError {
    // --- Lifecycle ---

    /// Contract has not been initialised via `init`.
    NotInitialized = 1,
    /// Contract is already initialised; `init` may not be called again.
    AlreadyInitialized = 2,

    // --- Authorization ---

    /// Caller is not the admin.
    Unauthorized = 3,
    /// Caller is not the dispute window's designated arbiter.
    NotArbiter = 4,
    /// The claimant address does not match the stream's recipient.
    ClaimantMismatch = 5,

    // --- Claim validation ---

    /// A batch contained a stream ID that was referenced more than once.
    DuplicateStreamId = 6,
    /// A batch was submitted with no stream IDs.
    EmptyBatch = 7,
    /// The requested claim amount was zero or negative.
    InvalidClaimAmount = 8,
    /// The claim arrival timestamp predates the dispute window's open time.
    ClaimBeforeWindowOpen = 9,
    /// The claim arrival timestamp is after the dispute window's deadline.
    ClaimAfterWindowClose = 10,
    /// A stream ID in a batch could not be decoded as a `u64`.
    MalformedStreamId = 11,

    // --- State machine ---

    /// The dispute window is not yet open; claims cannot be lodged.
    WindowNotOpen = 12,
    /// The dispute window has already been closed; no further claims accepted.
    WindowClosed = 13,
    /// A claim for this stream ID already exists in this window.
    ClaimAlreadyExists = 14,
    /// No claim for this stream ID was found in this window.
    ClaimNotFound = 15,
    /// The window was finalised; the arbiter cannot modify claims any further.
    WindowFinalised = 16,
    /// The window is already open; `open` may not be called again.
    WindowAlreadyOpen = 17,

    // --- Cross-contract (issue #418) ---

    /// The stream contract returned a typed error during a cross-contract call.
    ///
    /// The stream contract's internal discriminant is intentionally discarded.
    /// It is visible in the transaction's `diagnosticEvents` for off-chain
    /// tooling; this variant is what a dispute client should match on.
    StreamCallFailed = 18,
    /// The host raised an `Abort` trap when calling the stream contract,
    /// most commonly because the address has no deployed code.
    StreamContractMissing = 19,

    // --- Resource limits (issue #413) ---

    /// A batch exceeded `MAX_BATCH_CLAIM_SIZE`.  Chunk the IDs client-side.
    BatchTooLarge = 20,

    // --- Arithmetic ---

    /// A checked arithmetic operation overflowed or underflowed.
    Overflow = 21,

    // --- Archival (issue #417) ---

    /// The claim entry has already been extended to the maximum TTL for this
    /// ledger; no further extension is possible.
    TtlAlreadyMaximal = 22,

    // --- Input boundary validation (issue #571) ---

    /// A required identifier argument (e.g. a stream ID or window ID) was empty.
    EmptyIdentifier = 23,
    /// A numeric quantity argument was zero where a strictly positive value is required.
    ZeroQuantity = 24,
    /// A numeric quantity argument was negative or otherwise out of the accepted range.
    QuantityOutOfRange = 25,
    /// A caller-supplied payload exceeded the maximum permitted size.
    PayloadTooLarge = 26,
    /// A caller-supplied collection contained duplicate entries.
    DuplicateEntry = 27,
    /// A caller-supplied argument was malformed and could not be decoded or interpreted.
    MalformedInput = 28,
}

impl DisputeError {
    /// Alias for [`DisputeError::Overflow`] using arithmetic terminology.
    ///
    /// Provides a stable alias without touching the discriminant table.
    pub const ArithmeticOverflow: DisputeError = DisputeError::Overflow;
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every variant paired with its ABI-stable discriminant.  The order here
    /// mirrors the enum declaration so renumbering is caught immediately.
    const ALL_VARIANTS: &[(DisputeError, u32)] = &[
        (DisputeError::NotInitialized, 1),
        (DisputeError::AlreadyInitialized, 2),
        (DisputeError::Unauthorized, 3),
        (DisputeError::NotArbiter, 4),
        (DisputeError::ClaimantMismatch, 5),
        (DisputeError::DuplicateStreamId, 6),
        (DisputeError::EmptyBatch, 7),
        (DisputeError::InvalidClaimAmount, 8),
        (DisputeError::ClaimBeforeWindowOpen, 9),
        (DisputeError::ClaimAfterWindowClose, 10),
        (DisputeError::MalformedStreamId, 11),
        (DisputeError::WindowNotOpen, 12),
        (DisputeError::WindowClosed, 13),
        (DisputeError::ClaimAlreadyExists, 14),
        (DisputeError::ClaimNotFound, 15),
        (DisputeError::WindowFinalised, 16),
        (DisputeError::WindowAlreadyOpen, 17),
        (DisputeError::StreamCallFailed, 18),
        (DisputeError::StreamContractMissing, 19),
        (DisputeError::BatchTooLarge, 20),
        (DisputeError::Overflow, 21),
        (DisputeError::TtlAlreadyMaximal, 22),
    ];

    #[test]
    fn discriminants_are_abi_stable() {
        for (variant, expected) in ALL_VARIANTS {
            assert_eq!(*variant as u32, *expected);
        }
    }

    #[test]
    fn discriminants_are_contiguous_and_start_at_one() {
        // Boundary: the first variant must be 1 (0 is reserved for success).
        assert_eq!(ALL_VARIANTS.first().unwrap().1, 1);
        // Boundary: the last variant must be the highest discriminant.
        assert_eq!(ALL_VARIANTS.last().unwrap().1, 22);
        for (i, (_, disc)) in ALL_VARIANTS.iter().enumerate() {
            assert_eq!(*disc, (i as u32) + 1, "discriminant gap at index {i}");
        }
    }

    #[test]
    fn arithmetic_overflow_alias_matches_overflow() {
        assert_eq!(DisputeError::ArithmeticOverflow, DisputeError::Overflow);
        assert_eq!(DisputeError::ArithmeticOverflow as u32, 21);
    }

    #[test]
    fn equality_and_ordering_are_consistent() {
        // Happy path: identical variants compare equal.
        assert_eq!(DisputeError::EmptyBatch, DisputeError::EmptyBatch);
        // Negative path: distinct variants are not equal.
        assert_ne!(DisputeError::EmptyBatch, DisputeError::BatchTooLarge);
        // Ordering follows the discriminant table.
        assert!(DisputeError::NotInitialized < DisputeError::TtlAlreadyMaximal);
        assert!(DisputeError::Overflow > DisputeError::BatchTooLarge);
    }

    #[test]
    fn copy_and_clone_preserve_variant() {
        let original = DisputeError::ClaimNotFound;
        let copied = original;
        let cloned = original.clone();
        assert_eq!(original, copied);
        assert_eq!(original, cloned);
    }

    #[test]
    fn debug_formatting_is_non_empty() {
        for (variant, _) in ALL_VARIANTS {
            let rendered = format!("{variant:?}");
            assert!(!rendered.is_empty());
        }
    }
}
