//! Error definitions and categories for the factory contract.
//!
//! # Client Observability & Modular Error Architecture (Issue #362)
//!
//! Failure modes are modeled as typed, ABI-stable Soroban contract errors.
//! To provide enhanced client observability for SDKs, monitoring indexers,
//! and end-user frontends, error variants are categorized into distinct semantic
//! groups:
//!
//! | Group | Group Code | Category | Discriminants | Description |
//! |-------|------------|----------|---------------|-------------|
//! | **A** | `'A'` | Lifecycle | 1, 2 | Initialization and state lifetime |
//! | **B** | `'B'` | Authorization & Governance | 3, 5, 6 | Administrative privileges and two-step handoff |
//! | **C** | `'C'` | Parameter & Policy Validation | 4, 7, 8, 10, 15, 18, 19 | Creation parameters, durations, bounds, allowlists |
//! | **D** | `'D'` | Rate & Capacity Bounds | 9, 11, 14, 16, 17 | Throttling, deposit caps, active stream limits, velocity rates |
//! | **E** | `'E'` | Accounting & Safety | 12, 13, 20, 21 | State machine counters, pause controls, reentrancy, invariant assertions |
//!
//! Discriminants are part of the public ABI. Existing discriminant values
//! MUST remain stable and never be renumbered.

use soroban_sdk::contracterror;

/// Categorical error group representing failure domains for coarse client-side branching.
#[derive(Copy, Clone, Debug, Eq, PartialEq)]
pub enum ErrorCategory {
    /// Contract lifecycle errors (initialization).
    Lifecycle,
    /// Authorization and administrative governance errors.
    Authorization,
    /// Parameter validation, policy bounds, and allowlist rules.
    Validation,
    /// Rate limits, capacity quotas, and velocity constraints.
    CapacityAndRates,
    /// Contract accounting, pause status, re-entrancy, and security invariants.
    AccountingAndSafety,
}

impl ErrorCategory {
    /// Returns the uppercase group code character ('A' through 'E').
    pub const fn code(self) -> char {
        match self {
            Self::Lifecycle => 'A',
            Self::Authorization => 'B',
            Self::Validation => 'C',
            Self::CapacityAndRates => 'D',
            Self::AccountingAndSafety => 'E',
        }
    }

    /// Returns human-readable name of the error category.
    pub const fn name(self) -> &'static str {
        match self {
            Self::Lifecycle => "Lifecycle",
            Self::Authorization => "Authorization & Governance",
            Self::Validation => "Parameter & Policy Validation",
            Self::CapacityAndRates => "Rate & Capacity Bounds",
            Self::AccountingAndSafety => "Accounting & Safety",
        }
    }
}

/// Error codes for the factory contract.
#[contracterror]
#[derive(Clone, Copy, Debug, Eq, PartialEq, PartialOrd, Ord)]
#[repr(u32)]
pub enum FactoryError {
    // -----------------------------------------------------------------------
    // Group A — Lifecycle (1..=2)
    // -----------------------------------------------------------------------
    /// Contract has not been initialised.
    NotInitialized = 1,
    /// Contract is already initialised.
    AlreadyInitialized = 2,

    // -----------------------------------------------------------------------
    // Group B — Authorization & Governance (3, 5, 6)
    // -----------------------------------------------------------------------
    /// Caller is not the admin.
    Unauthorized = 3,
    /// The requested implementation hash is not the governance-approved hash.
    UnauthorizedImplementation = 22,
    /// The proposed admin cannot be set: it is the zero address or the factory
    /// contract itself, either of which would permanently lock the factory.
    InvalidNewAdmin = 5,
    /// `accept_admin` was called but no admin transfer has been proposed.
    NoPendingAdmin = 6,

    // -----------------------------------------------------------------------
    // Group C — Parameter & Policy Validation (4, 7, 8, 10, 15, 18, 19)
    // -----------------------------------------------------------------------
    /// The recipient is not allowlisted.
    AllowlistDenied = 4,
    /// Duration is zero, overflows, or violates configured min/max duration bounds.
    InvalidDuration = 7,
    /// The token address is not on the factory's approved-token allowlist.
    TokenNotAllowed = 8,
    /// Rate limit configuration parameters are invalid (e.g. zero creations or zero window).
    InvalidRateLimit = 10,
    /// Rate bounds configuration is invalid (e.g. negative rate or min_rate > max_rate).
    InvalidRateBounds = 15,
    /// Deposit amount is non-positive or exceeds maximum allowable integer bounds.
    InvalidDeposit = 18,
    /// Cliff timestamp is invalid (outside `[start_time, end_time]`).
    InvalidCliff = 19,

    // -----------------------------------------------------------------------
    // Group D — Rate & Capacity Bounds (9, 11, 14, 16, 17)
    // -----------------------------------------------------------------------
    /// Sender has exceeded maximum allowed stream creations in the rolling ledger window.
    RateLimitExceeded = 9,
    /// Maximum active streams capacity cap reached or capacity quota exceeded.
    CapacityCapExceeded = 11,
    /// Deposit amount exceeds the factory-configured maximum deposit cap.
    DepositCapExceeded = 14,
    /// Stream flow rate is below the configured minimum per-second rate.
    RateBelowMinimum = 16,
    /// Stream flow rate exceeds the configured maximum per-second rate.
    RateAboveMaximum = 17,

    // -----------------------------------------------------------------------
    // Group E — Accounting & Safety (12, 13, 20, 21)
    // -----------------------------------------------------------------------
    /// Attempted to decrement active stream count when active streams is already zero.
    ActiveStreamCountUnderflow = 12,
    /// Stream creation is currently paused by governance policy.
    CreationPaused = 13,
    /// A re-entrant call was detected; the factory is already executing a state-modifying call.
    ReentrancyGuard = 20,
    /// A post-condition invariant check failed after a state mutation.
    InvariantViolation = 21,
}

impl FactoryError {
    /// Canonical human-readable description for each error variant.
    ///
    /// Useful for SDKs, off-chain client tooling, and monitoring systems to
    /// decode numeric host errors into clear descriptive diagnostics.
    pub const fn message(self) -> &'static str {
        match self {
            FactoryError::NotInitialized => "factory contract has not been initialized",
            FactoryError::AlreadyInitialized => "factory contract is already initialized",
            FactoryError::Unauthorized => "caller is not authorized as factory admin",
            FactoryError::UnauthorizedImplementation => {
                "implementation wasm hash is not approved by governance"
            }
            FactoryError::AllowlistDenied => "recipient address is not on the approved allowlist",
            FactoryError::InvalidNewAdmin => {
                "proposed admin cannot be the zero address or the factory contract itself"
            }
            FactoryError::NoPendingAdmin => "no admin transfer proposal is currently pending",
            FactoryError::InvalidDuration => {
                "stream duration violates factory min/max duration policy"
            }
            FactoryError::TokenNotAllowed => "token address is not on the approved token allowlist",
            FactoryError::RateLimitExceeded => {
                "sender creation rate limit exceeded for the current window"
            }
            FactoryError::InvalidRateLimit => {
                "rate limit window and creations-per-window must be greater than zero"
            }
            FactoryError::CapacityCapExceeded => "active stream count exceeds maximum capacity cap",
            FactoryError::ActiveStreamCountUnderflow => {
                "cannot decrement active stream count below zero"
            }
            FactoryError::CreationPaused => "stream creation is currently paused",
            FactoryError::DepositCapExceeded => {
                "deposit amount exceeds the factory-configured maximum deposit cap"
            }
            FactoryError::InvalidRateBounds => {
                "rate bounds configuration is invalid"
            }
            FactoryError::RateBelowMinimum => {
                "stream flow rate is below the configured minimum per-second rate"
            }
            FactoryError::RateAboveMaximum => {
                "stream flow rate exceeds the configured maximum per-second rate"
            }
            FactoryError::InvalidDeposit => {
                "deposit amount is non-positive or exceeds maximum allowable integer bounds"
            }
            FactoryError::InvalidCliff => {
                "cliff timestamp is outside the valid stream time range"
            }
            FactoryError::ReentrancyGuard => {
                "re-entrant call detected while factory is executing a state-modifying call"
            }
            FactoryError::InvariantViolation => {
                "post-condition invariant check failed after a state mutation"
            }
        }
    }

    /// Returns the numeric error code (ABI-stable discriminant).
    ///
    /// Implemented as a direct `const` match on the discriminant so hot paths
    /// avoid any intermediate storage/map lookup or allocation.
    pub const fn code(self) -> u32 {
        self as u32
    }

    /// Returns the canonical error name for each variant.
    pub const fn name(self) -> &'static str {
        match self {
            FactoryError::NotInitialized => "NotInitialized",
            FactoryError::AlreadyInitialized => "AlreadyInitialized",
            FactoryError::Unauthorized => "Unauthorized",
            FactoryError::UnauthorizedImplementation => "UnauthorizedImplementation",
            FactoryError::AllowlistDenied => "AllowlistDenied",
            FactoryError::InvalidNewAdmin => "InvalidNewAdmin",
            FactoryError::NoPendingAdmin => "NoPendingAdmin",
            FactoryError::InvalidDuration => "InvalidDuration",
            FactoryError::TokenNotAllowed => "TokenNotAllowed",
            FactoryError::RateLimitExceeded => "RateLimitExceeded",
            FactoryError::InvalidRateLimit => "InvalidRateLimit",
            FactoryError::CapacityCapExceeded => "CapacityCapExceeded",
            FactoryError::ActiveStreamCountUnderflow => "ActiveStreamCountUnderflow",
            FactoryError::CreationPaused => "CreationPaused",
            FactoryError::DepositCapExceeded => "DepositCapExceeded",
            FactoryError::InvalidRateBounds => "InvalidRateBounds",
            FactoryError::RateBelowMinimum => "RateBelowMinimum",
            FactoryError::RateAboveMaximum => "RateAboveMaximum",
            FactoryError::InvalidDeposit => "InvalidDeposit",
            FactoryError::InvalidCliff => "InvalidCliff",
            FactoryError::ReentrancyGuard => "ReentrancyGuard",
            FactoryError::InvariantViolation => "InvariantViolation",
        }
    }

    /// Returns the semantic category for this error variant.
    ///
    /// Implemented as a direct `const` match so callers avoid any map lookup
    /// or allocation when classifying errors.
    pub const fn category(self) -> ErrorCategory {
        match self {
            FactoryError::NotInitialized | FactoryError::AlreadyInitialized => {
                ErrorCategory::Lifecycle
            }
            FactoryError::Unauthorized
            | FactoryError::UnauthorizedImplementation
            | FactoryError::InvalidNewAdmin
            | FactoryError::NoPendingAdmin => ErrorCategory::Authorization,
            FactoryError::AllowlistDenied
            | FactoryError::InvalidDuration
            | FactoryError::TokenNotAllowed
            | FactoryError::InvalidRateLimit
            | FactoryError::InvalidRateBounds
            | FactoryError::InvalidDeposit
            | FactoryError::InvalidCliff => ErrorCategory::Validation,
            FactoryError::RateLimitExceeded
            | FactoryError::CapacityCapExceeded
            | FactoryError::DepositCapExceeded
            | FactoryError::RateBelowMinimum
            | FactoryError::RateAboveMaximum => ErrorCategory::CapacityAndRates,
            FactoryError::ActiveStreamCountUnderflow
            | FactoryError::CreationPaused
            | FactoryError::ReentrancyGuard
            | FactoryError::InvariantViolation => ErrorCategory::AccountingAndSafety,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// All variants in discriminant order, used to verify behavior-preserving
    /// lookups and metering assertions.
    const ALL_ERRORS: [FactoryError; 22] = [
        FactoryError::NotInitialized,
        FactoryError::AlreadyInitialized,
        FactoryError::Unauthorized,
        FactoryError::AllowlistDenied,
        FactoryError::InvalidNewAdmin,
        FactoryError::NoPendingAdmin,
        FactoryError::InvalidDuration,
        FactoryError::TokenNotAllowed,
        FactoryError::RateLimitExceeded,
        FactoryError::InvalidRateLimit,
        FactoryError::CapacityCapExceeded,
        FactoryError::ActiveStreamCountUnderflow,
        FactoryError::CreationPaused,
        FactoryError::DepositCapExceeded,
        FactoryError::InvalidRateBounds,
        FactoryError::RateBelowMinimum,
        FactoryError::RateAboveMaximum,
        FactoryError::InvalidDeposit,
        FactoryError::InvalidCliff,
        FactoryError::ReentrancyGuard,
        FactoryError::InvariantViolation,
        FactoryError::UnauthorizedImplementation,
    ];

    #[test]
    fn code_matches_discriminant_without_allocation() {
        // `code()` is a direct cast; verify it equals the ABI discriminant
        // and that repeated calls are stable (no hidden state/allocation).
        for err in ALL_ERRORS {
            let first = err.code();
            let second = err.code();
            assert_eq!(first, second);
            assert_eq!(first, err as u32);
        }
    }

    #[test]
    fn lookups_are_const_and_non_allocating() {
        // `name()`, `message()`, and `category()` are `const fn` returning
        // static references / Copy values, so they cannot allocate.
        for err in ALL_ERRORS {
            let name = err.name();
            let msg = err.message();
            let cat = err.category();
            assert!(!name.is_empty());
            assert!(!msg.is_empty());
            assert!('A' <= cat.code() && cat.code() <= 'E');
        }
    }

    #[test]
    fn category_group_codes_are_stable() {
        assert_eq!(ErrorCategory::Lifecycle.code(), 'A');
        assert_eq!(ErrorCategory::Authorization.code(), 'B');
        assert_eq!(ErrorCategory::Validation.code(), 'C');
        assert_eq!(ErrorCategory::CapacityAndRates.code(), 'D');
        assert_eq!(ErrorCategory::AccountingAndSafety.code(), 'E');
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ALL_ERRORS: [FactoryError; 22] = [
        FactoryError::NotInitialized,
        FactoryError::AlreadyInitialized,
        FactoryError::Unauthorized,
        FactoryError::UnauthorizedImplementation,
        FactoryError::InvalidNewAdmin,
        FactoryError::NoPendingAdmin,
        FactoryError::AllowlistDenied,
        FactoryError::InvalidDuration,
        FactoryError::TokenNotAllowed,
        FactoryError::InvalidRateLimit,
        FactoryError::InvalidRateBounds,
        FactoryError::InvalidDeposit,
        FactoryError::InvalidCliff,
        FactoryError::RateLimitExceeded,
        FactoryError::CapacityCapExceeded,
        FactoryError::DepositCapExceeded,
        FactoryError::RateBelowMinimum,
        FactoryError::RateAboveMaximum,
        FactoryError::ActiveStreamCountUnderflow,
        FactoryError::CreationPaused,
        FactoryError::ReentrancyGuard,
        FactoryError::InvariantViolation,
    ];

    #[test]
    fn category_codes_and_names_are_stable() {
        assert_eq!(ErrorCategory::Lifecycle.code(), 'A');
        assert_eq!(ErrorCategory::Authorization.code(), 'B');
        assert_eq!(ErrorCategory::Validation.code(), 'C');
        assert_eq!(ErrorCategory::CapacityAndRates.code(), 'D');
        assert_eq!(ErrorCategory::AccountingAndSafety.code(), 'E');

        assert_eq!(ErrorCategory::Lifecycle.name(), "Lifecycle");
        assert_eq!(ErrorCategory::Authorization.name(), "Authorization & Governance");
        assert_eq!(ErrorCategory::Validation.name(), "Parameter & Policy Validation");
        assert_eq!(ErrorCategory::CapacityAndRates.name(), "Rate & Capacity Bounds");
        assert_eq!(ErrorCategory::AccountingAndSafety.name(), "Accounting & Safety");
    }

    #[test]
    fn error_codes_match_abi_discriminants() {
        assert_eq!(FactoryError::NotInitialized.code(), 1);
        assert_eq!(FactoryError::AlreadyInitialized.code(), 2);
        assert_eq!(FactoryError::Unauthorized.code(), 3);
        assert_eq!(FactoryError::AllowlistDenied.code(), 4);
        assert_eq!(FactoryError::InvalidNewAdmin.code(), 5);
        assert_eq!(FactoryError::NoPendingAdmin.code(), 6);
        assert_eq!(FactoryError::InvalidDuration.code(), 7);
        assert_eq!(FactoryError::TokenNotAllowed.code(), 8);
        assert_eq!(FactoryError::RateLimitExceeded.code(), 9);
        assert_eq!(FactoryError::InvalidRateLimit.code(), 10);
        assert_eq!(FactoryError::CapacityCapExceeded.code(), 11);
        assert_eq!(FactoryError::ActiveStreamCountUnderflow.code(), 12);
        assert_eq!(FactoryError::CreationPaused.code(), 13);
        assert_eq!(FactoryError::DepositCapExceeded.code(), 14);
        assert_eq!(FactoryError::InvalidRateBounds.code(), 15);
        assert_eq!(FactoryError::RateBelowMinimum.code(), 16);
        assert_eq!(FactoryError::RateAboveMaximum.code(), 17);
        assert_eq!(FactoryError::InvalidDeposit.code(), 18);
        assert_eq!(FactoryError::InvalidCliff.code(), 19);
        assert_eq!(FactoryError::ReentrancyGuard.code(), 20);
        assert_eq!(FactoryError::InvariantViolation.code(), 21);
        assert_eq!(FactoryError::UnauthorizedImplementation.code(), 22);
    }

    #[test]
    fn error_names_are_non_empty_and_unique() {
        let mut seen: Vec<&'static str> = Vec::new();
        for err in ALL_ERRORS {
            let name = err.name();
            assert!(!name.is_empty(), "error name must not be empty");
            assert!(!seen.contains(&name), "duplicate error name: {name}");
            seen.push(name);
        }
        assert_eq!(seen.len(), ALL_ERRORS.len());
    }

    #[test]
    fn error_messages_are_non_empty_and_unique() {
        let mut seen: Vec<&'static str> = Vec::new();
        for err in ALL_ERRORS {
            let msg = err.message();
            assert!(!msg.is_empty(), "error message must not be empty");
            assert!(!seen.contains(&msg), "duplicate error message: {msg}");
            seen.push(msg);
        }
        assert_eq!(seen.len(), ALL_ERRORS.len());
    }

    #[test]
    fn error_categories_are_assigned_correctly() {
        assert_eq!(FactoryError::NotInitialized.category(), ErrorCategory::Lifecycle);
        assert_eq!(FactoryError::AlreadyInitialized.category(), ErrorCategory::Lifecycle);

        assert_eq!(FactoryError::Unauthorized.category(), ErrorCategory::Authorization);
        assert_eq!(
            FactoryError::UnauthorizedImplementation.category(),
            ErrorCategory::Authorization
        );
        assert_eq!(FactoryError::InvalidNewAdmin.category(), ErrorCategory::Authorization);
        assert_eq!(FactoryError::NoPendingAdmin.category(), ErrorCategory::Authorization);

        assert_eq!(FactoryError::AllowlistDenied.category(), ErrorCategory::Validation);
        assert_eq!(FactoryError::InvalidDuration.category(), ErrorCategory::Validation);
        assert_eq!(FactoryError::TokenNotAllowed.category(), ErrorCategory::Validation);
        assert_eq!(FactoryError::InvalidRateLimit.category(), ErrorCategory::Validation);
        assert_eq!(FactoryError::InvalidRateBounds.category(), ErrorCategory::Validation);
        assert_eq!(FactoryError::InvalidDeposit.category(), ErrorCategory::Validation);
        assert_eq!(FactoryError::InvalidCliff.category(), ErrorCategory::Validation);

        assert_eq!(FactoryError::RateLimitExceeded.category(), ErrorCategory::CapacityAndRates);
        assert_eq!(FactoryError::CapacityCapExceeded.category(), ErrorCategory::CapacityAndRates);
        assert_eq!(FactoryError::DepositCapExceeded.category(), ErrorCategory::CapacityAndRates);
        assert_eq!(FactoryError::RateBelowMinimum.category(), ErrorCategory::CapacityAndRates);
        assert_eq!(FactoryError::RateAboveMaximum.category(), ErrorCategory::CapacityAndRates);

        assert_eq!(
            FactoryError::ActiveStreamCountUnderflow.category(),
            ErrorCategory::AccountingAndSafety
        );
        assert_eq!(FactoryError::CreationPaused.category(), ErrorCategory::AccountingAndSafety);
        assert_eq!(FactoryError::ReentrancyGuard.category(), ErrorCategory::AccountingAndSafety);
        assert_eq!(
            FactoryError::InvariantViolation.category(),
            ErrorCategory::AccountingAndSafety
        );
    }

    #[test]
    fn error_codes_are_unique_and_within_bounds() {
        let mut seen: Vec<u32> = Vec::new();
        for err in ALL_ERRORS {
            let code = err.code();
            assert!(code >= 1, "error code must be positive");
            assert!(code <= 22, "error code out of expected range: {code}");
            assert!(!seen.contains(&code), "duplicate error code: {code}");
            seen.push(code);
        }
        assert_eq!(seen.len(), ALL_ERRORS.len());
    }

    #[test]
    fn error_ordering_follows_discriminants() {
        assert!(FactoryError::NotInitialized < FactoryError::AlreadyInitialized);
        assert!(FactoryError::AlreadyInitialized < FactoryError::Unauthorized);
        assert!(FactoryError::InvariantViolation < FactoryError::UnauthorizedImplementation);
    }
}
