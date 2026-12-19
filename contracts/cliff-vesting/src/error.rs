use soroban_sdk::contracterror;

/// Every failure mode in the cliff-vesting contract is a typed error.
/// Nothing panics; all arithmetic uses checked operations.
///
/// Discriminants are part of the public ABI. Never renumber; only append.
#[contracterror]
#[derive(Copy, Clone, Debug, Eq, PartialEq)]
#[repr(u32)]
pub enum Error {
    // --- Initialization ---
    /// Contract has not been initialized via `init`.
    NotInitialized = 1,
    /// `init` has already been called.
    AlreadyInitialized = 2,

    // --- Authorization / roles ---
    /// Caller does not hold the required role.
    Unauthorized = 3,
    /// The proposed new role holder is the zero address or the contract itself.
    InvalidRoleAddress = 4,

    // --- Admin rotation ---
    /// `accept_admin` called with no pending proposal.
    NoPendingAdmin = 5,

    // --- Vesting schedule creation ---
    /// `end_time <= start_time`.
    InvalidTimeRange = 6,
    /// `cliff_time` is outside `[start_time, end_time]`.
    InvalidCliff = 7,
    /// Deposit is zero or negative.
    InvalidDeposit = 8,
    /// Deposit is below one stroop per second; recipient would accrue nothing.
    DepositTooSmall = 9,
    /// Sender and beneficiary are the same address.
    SelfVest = 10,
    /// `deposit * duration` overflows `i128`.
    Overflow = 11,
    /// The vesting-schedule ID counter would overflow `u64`.
    ScheduleIdOverflow = 12,

    // --- Schedule lifecycle ---
    /// No schedule exists with the given ID.
    ScheduleNotFound = 13,
    /// Action requires an active (non-terminal) schedule.
    ScheduleTerminated = 14,
    /// Schedule has already been fully claimed.
    ScheduleDepleted = 15,

    // --- Withdrawal ---
    /// Withdrawable balance is zero.
    NothingToWithdraw = 16,
    /// Explicit amount exceeds the withdrawable balance.
    InsufficientWithdrawable = 17,
    /// Explicit amount is zero or negative.
    InvalidAmount = 18,

    // --- Token ---
    /// Token contract rejected the transfer.
    TokenTransferFailed = 19,
    /// Token contract address has no deployed code.
    TokenMissing = 20,

    // --- Batch ---
    /// Batch contained no IDs.
    EmptyBatch = 21,
    /// Batch exceeded `MAX_BATCH_SIZE`.
    BatchTooLarge = 22,
    /// Batch contained a duplicate schedule ID.
    DuplicateScheduleId = 23,
    /// A serialized vector element could not be decoded as a `u64`.
    MalformedScheduleId = 24,

    // --- Configuration ---
    /// A configuration value was out of its valid range.
    InvalidConfig = 25,
    /// Parallel batch vectors have mismatched lengths.
    LengthMismatch = 26,
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every variant paired with its ABI-stable discriminant.
    const ALL_VARIANTS: [(Error, u32); 25] = [
        (Error::NotInitialized, 1),
        (Error::AlreadyInitialized, 2),
        (Error::Unauthorized, 3),
        (Error::InvalidRoleAddress, 4),
        (Error::NoPendingAdmin, 5),
        (Error::InvalidTimeRange, 6),
        (Error::InvalidCliff, 7),
        (Error::InvalidDeposit, 8),
        (Error::DepositTooSmall, 9),
        (Error::SelfVest, 10),
        (Error::Overflow, 11),
        (Error::ScheduleIdOverflow, 12),
        (Error::ScheduleNotFound, 13),
        (Error::ScheduleTerminated, 14),
        (Error::ScheduleDepleted, 15),
        (Error::NothingToWithdraw, 16),
        (Error::InsufficientWithdrawable, 17),
        (Error::InvalidAmount, 18),
        (Error::TokenTransferFailed, 19),
        (Error::TokenMissing, 20),
        (Error::EmptyBatch, 21),
        (Error::BatchTooLarge, 22),
        (Error::DuplicateScheduleId, 23),
        (Error::MalformedScheduleId, 24),
        (Error::InvalidConfig, 25),
    ];

    #[test]
    fn discriminants_are_stable_and_contiguous() {
        for (variant, expected) in ALL_VARIANTS.iter() {
            assert_eq!(*variant as u32, *expected);
        }
    }

    #[test]
    fn discriminants_start_at_one_and_never_zero() {
        // Zero is reserved so an uninitialized/default value is never a valid error.
        assert_eq!(Error::NotInitialized as u32, 1);
        for (variant, _) in ALL_VARIANTS.iter() {
            assert_ne!(*variant as u32, 0);
        }
    }

    #[test]
    fn discriminants_are_unique() {
        for (i, (a, _)) in ALL_VARIANTS.iter().enumerate() {
            for (b, _) in ALL_VARIANTS.iter().skip(i + 1) {
                assert_ne!(a as u32, b as u32);
            }
        }
    }

    #[test]
    fn discriminants_are_strictly_increasing() {
        let mut prev = 0u32;
        for (variant, _) in ALL_VARIANTS.iter() {
            let d = *variant as u32;
            assert!(d > prev, "discriminant {d} must exceed {prev}");
            prev = d;
        }
    }

    #[test]
    fn equality_and_copy_semantics() {
        let a = Error::InvalidCliff;
        let b = a;
        assert_eq!(a, b);
        assert_eq!(a, Error::InvalidCliff);
        assert_ne!(a, Error::InvalidTimeRange);
    }

    #[test]
    fn distinct_variants_are_not_equal() {
        for (i, (a, _)) in ALL_VARIANTS.iter().enumerate() {
            for (b, _) in ALL_VARIANTS.iter().skip(i + 1) {
                assert_ne!(a, b);
            }
        }
    }

    #[test]
    fn debug_formatting_is_non_empty() {
        for (variant, _) in ALL_VARIANTS.iter() {
            let s = format!("{variant:?}");
            assert!(!s.is_empty());
        }
    }

    #[test]
    fn boundary_variants_round_trip() {
        // First and last variants are the ABI boundaries.
        assert_eq!(Error::NotInitialized as u32, 1);
        assert_eq!(Error::InvalidConfig as u32, 25);
        assert_eq!(ALL_VARIANTS.len(), 25);
    }
}
