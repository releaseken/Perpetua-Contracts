use soroban_sdk::contracterror;

/// Every failure mode in the fee-accrual contract, as a typed, client-observable
/// error.
///
/// # Design rationale (issue #385, issue #389)
///
/// Errors are split into five semantic groups so client tooling and SDKs can
/// branch on failure domains without matching every individual discriminant:
///
/// | Group | Discriminants | Category | Meaning |
/// |-------|--------------|----------|---------|
/// | Initialization | 1–2 | Group A | Contract lifecycle |
/// | Authorization | 3–6, 19–20 | Group B | Caller identity & role permissions |
/// | Validation | 7–10, 21, 25 | Group C | Fee configuration and parameter bounds |
/// | Accounting | 11–14, 22 | Group D | Accrual, claim, and balance states |
/// | Arithmetic / Limits | 15–18, 23–24, 26 | Group E | Arithmetic guards, batch bounds, and re-entrancy |
///
/// # ABI contract
///
/// Discriminants are part of the public ABI and MUST NOT be renumbered or
/// reused. New variants must be appended with the next unused discriminant.
///
/// # Invariants
///
/// * Every variant maps to exactly one group via [`FeeError::group`].
/// * Every variant has a non-empty canonical message via [`FeeError::message`].
/// * Errors are returned, never panicked, for all caller-reachable failure
///   modes; a panic indicates an internal bug, not a user error.
///
/// # Authorization assumptions
///
/// Authorization variants (`Unauthorized`, `CallerNotAuthorized`,
/// `UnauthorizedRole`, `NoPendingAdmin`, `InvalidNewAdmin`, `InvalidRoleAddress`)
/// are only returned after the contract has verified the caller's identity via
/// `require_auth`; they never leak whether an unrelated account exists.
///
/// # Usage example
///
/// ```ignore
/// // Integrator sequence: initialize, then accrue and claim fees.
/// // 1. init(admin, token, bps) -> Err(AlreadyInitialized) on re-init.
/// // 2. accrue(stream_id, amount) -> Err(InvalidStreamId | InvalidAmount |
/// //    CallerNotAuthorized | ContractPaused | ReentrancyGuard).
/// // 3. claim(stream_id, amount) -> Err(ZeroFeeAccrual |
/// //    InsufficientAccruedFees | FeeRecordNotFound | FeeAlreadySettled).
/// // Branch on `err.group()` for coarse handling, or match the variant for
/// // precise recovery; `err.message()` yields a stable human-readable string.
/// ```
#[contracterror]
#[derive(Copy, Clone, Debug, Eq, PartialEq)]
#[repr(u32)]
pub enum FeeError {
    // -----------------------------------------------------------------------
    // Group A — Initialization
    // -----------------------------------------------------------------------
    /// Contract has not been initialized via `init`.
    NotInitialized = 1,
    /// `init` has already been called; re-initialization is not permitted.
    AlreadyInitialized = 2,

    // -----------------------------------------------------------------------
    // Group B — Authorization
    // -----------------------------------------------------------------------
    /// Caller is not the registered admin; admin-gated operation refused.
    Unauthorized = 3,
    /// Caller is not an authorized fee distributor or caller.
    CallerNotAuthorized = 4,
    /// `accept_admin` was called but no two-step rotation proposal is pending.
    NoPendingAdmin = 5,
    /// The proposed new admin is the zero address or the contract itself;
    /// installing either would permanently lock all admin-gated operations.
    InvalidNewAdmin = 6,

    // -----------------------------------------------------------------------
    // Group C — Configuration & Parameter Validation
    // -----------------------------------------------------------------------
    /// The fee split in basis points exceeds 10,000 (100%).
    InvalidBpsRate = 7,
    /// The recipient address is invalid, null, or zero.
    InvalidFeeRecipient = 8,
    /// The stream or reference identifier provided is invalid or zero.
    InvalidStreamId = 9,
    /// The token address is invalid or contract has no deployed code.
    InvalidTokenAddress = 10,

    // -----------------------------------------------------------------------
    // Group D — Accounting & Balances
    // -----------------------------------------------------------------------
    /// No accrued fee balance exists or nothing is available to sweep or withdraw.
    ZeroFeeAccrual = 11,
    /// The requested fee claim amount exceeds accrued uncollected balance.
    InsufficientAccruedFees = 12,
    /// No record found for the queried fee account or stream fee entry.
    FeeRecordNotFound = 13,
    /// Fee accrual for this stream has already settled or is in a terminal state.
    FeeAlreadySettled = 14,

    // -----------------------------------------------------------------------
    // Group E — Arithmetic & Batch Limits
    // -----------------------------------------------------------------------
    /// A checked arithmetic operation overflowed or underflowed.
    ArithmeticOverflow = 15,
    /// Batch fee accrual or distribution list was submitted empty.
    EmptyBatch = 16,
    /// Batch exceeds maximum allowed batch size limit.
    BatchTooLarge = 17,
    /// An internal accounting invariant was violated; transaction aborted.
    InvariantViolation = 18,

    // -----------------------------------------------------------------------
    // Role Authorization Additions (Issue #385)
    // -----------------------------------------------------------------------
    /// Caller is not authorized for the requested role-gated operation.
    UnauthorizedRole = 19,
    /// Proposed role address is invalid (zero address or contract itself).
    InvalidRoleAddress = 20,
    /// Contract is currently paused by emergency admin.
    ContractPaused = 21,
    /// Contract is already unpaused.
    ContractNotPaused = 22,

    // -----------------------------------------------------------------------
    // Cross-Contract Batch Claims & Coalescing (Issue #391)
    // -----------------------------------------------------------------------
    /// Batch contains duplicate stream IDs; rejected to prevent double-counting.
    DuplicateStreamId = 23,
    /// Parallel vectors passed to a batch operation have mismatched lengths.
    LengthMismatch = 24,
    /// Gross accrual amount must be strictly positive (> 0).
    InvalidAmount = 25,

    // -----------------------------------------------------------------------
    // Re-entrancy Protection (Issue #388)
    // -----------------------------------------------------------------------
    /// Re-entrancy guard triggered; concurrent or recursive invocation rejected (Issue #388).
    ReentrancyGuard = 26,
}

impl FeeError {
    /// Canonical human-readable message for each error variant.
    ///
    /// # Parameters
    ///
    /// * `self` — the error variant to describe. Takes `self` by value because
    ///   [`FeeError`] is `Copy`.
    ///
    /// # Returns
    ///
    /// A `'static` string suitable for logs, RPC error payloads, and UI display.
    /// The text is stable across releases and never empty.
    ///
    /// # Errors
    ///
    /// This function is total: it cannot fail and never panics. Every variant
    /// is matched exhaustively, so adding a variant without a message is a
    /// compile-time error.
    ///
    /// # Security / authorization
    ///
    /// Messages are intentionally generic and MUST NOT embed caller addresses,
    /// balances, or other sensitive state; they are safe to surface to any
    /// client regardless of authorization.
    pub const fn message(self) -> &'static str {
        match self {
            FeeError::NotInitialized => "contract has not been initialized",
            FeeError::AlreadyInitialized => "contract is already initialized",
            FeeError::Unauthorized => "caller is not the admin",
            FeeError::CallerNotAuthorized => "caller is not authorized to accrue or claim fees",
            FeeError::NoPendingAdmin => "no admin rotation proposal is pending",
            FeeError::InvalidNewAdmin => {
                "proposed admin is the zero address or the contract itself"
            }
            FeeError::InvalidBpsRate => "fee rate exceeds maximum allowed 10,000 basis points",
            FeeError::InvalidFeeRecipient => "fee recipient must be a valid non-zero address",
            FeeError::InvalidStreamId => "stream ID must be greater than zero",
            FeeError::InvalidTokenAddress => "token address must be valid and non-zero",
            FeeError::ZeroFeeAccrual => "accrued fee balance is zero; nothing to claim",
            FeeError::InsufficientAccruedFees => {
                "requested claim exceeds currently accrued fee balance"
            }
            FeeError::FeeRecordNotFound => "fee accrual record not found for the given stream",
            FeeError::FeeAlreadySettled => "fee record is already settled and terminal",
            FeeError::ArithmeticOverflow => "checked arithmetic overflow or underflow occurred",
            FeeError::EmptyBatch => "batch must contain at least one fee entry",
            FeeError::BatchTooLarge => "batch exceeds MAX_BATCH_SIZE; split into smaller batches",
            FeeError::InvariantViolation => {
                "post-condition invariant check failed; state desync detected"
            }
            FeeError::UnauthorizedRole => "caller does not possess required role authorization",
            FeeError::InvalidRoleAddress => {
                "role address cannot be zero address or contract address"
            }
            FeeError::ContractPaused => "fee-accrual contract is currently paused",
            FeeError::ContractNotPaused => "fee-accrual contract is not paused",
            FeeError::DuplicateStreamId => {
                "batch contains duplicate stream IDs; deduplicate before invoking"
            }
            FeeError::LengthMismatch => {
                "parallel batch input vectors must have identical lengths"
            }
            FeeError::InvalidAmount => "fee accrual gross amount must be strictly positive",
            FeeError::ReentrancyGuard => {
                "re-entrancy guard triggered; concurrent or recursive invocation rejected"
            }
        }
    }

    /// Coarse semantic group for this error, used by clients to branch on
    /// failure domains without matching every discriminant.
    ///
    /// # Parameters
    ///
    /// * `self` — the error variant to classify. Takes `self` by value because
    ///   [`FeeError`] is `Copy`.
    ///
    /// # Returns
    ///
    /// A `'static` group label, one of:
    ///
    /// * `"initialization"` — Group A (lifecycle: `NotInitialized`,
    ///   `AlreadyInitialized`).
    /// * `"authorization"` — Group B (caller identity and role permissions).
    /// * `"validation"` — Group C (fee configuration and parameter bounds).
    /// * `"accounting"` — Group D (accrual, claim, and balance states).
    /// * `"arithmetic"` — Group E (arithmetic guards, batch bounds, and
    ///   re-entrancy).
    ///
    /// # Errors
    ///
    /// This function is total: it cannot fail and never panics. The match is
    /// exhaustive, so every variant is guaranteed to map to exactly one group.
    ///
    /// # Security / authorization
    ///
    /// Group labels carry no sensitive data and are safe to expose to any
    /// client. They are stable identifiers and should be compared as strings,
    /// not parsed.
    pub const fn group(self) -> &'static str {
        match self {
            FeeError::NotInitialized | FeeError::AlreadyInitialized => "initialization",
            FeeError::Unauthorized
            | FeeError::CallerNotAuthorized
            | FeeError::NoPendingAdmin
            | FeeError::InvalidNewAdmin
            | FeeError::UnauthorizedRole
            | FeeError::InvalidRoleAddress => "authorization",
            FeeError::InvalidBpsRate
            | FeeError::InvalidFeeRecipient
            | FeeError::InvalidStreamId
            | FeeError::InvalidTokenAddress
            | FeeError::ContractPaused
            | FeeError::ContractNotPaused
            | FeeError::InvalidAmount => "validation",
            FeeError::ZeroFeeAccrual
            | FeeError::InsufficientAccruedFees
            | FeeError::FeeRecordNotFound
            | FeeError::FeeAlreadySettled => "accounting",
            FeeError::ArithmeticOverflow
            | FeeError::EmptyBatch
            | FeeError::BatchTooLarge
            | FeeError::InvariantViolation
            | FeeError::DuplicateStreamId
            | FeeError::LengthMismatch
            | FeeError::ReentrancyGuard => "arithmetic",
        }
    }
}
