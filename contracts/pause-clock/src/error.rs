use soroban_sdk::contracterror;

/// Every failure mode in the pause-clock contract is a typed error.
/// Nothing panics: all arithmetic uses checked operations and maps
/// edge-cases to [`Error::Overflow`].
///
/// Discriminants are part of the public ABI. Never renumber an existing
/// variant; only append new ones at the end.
///
/// # Client observability guide
///
/// Clients should match on these variants rather than on numeric codes.
/// Each section below groups variants by the category of failure so that
/// a client can present a meaningful message:
///
/// * **Initialization** — [`NotInitialized`](Self::NotInitialized),
///   [`AlreadyInitialized`](Self::AlreadyInitialized)
/// * **Authorization** — [`Unauthorized`](Self::Unauthorized),
///   [`CallerNotStreamContract`](Self::CallerNotStreamContract)
/// * **Admin rotation** — [`InvalidNewAdmin`](Self::InvalidNewAdmin),
///   [`NoPendingAdmin`](Self::NoPendingAdmin)
/// * **Clock state** — [`AlreadyPaused`](Self::AlreadyPaused),
///   [`NotPaused`](Self::NotPaused), [`StreamNotFound`](Self::StreamNotFound)
/// * **Arithmetic** — [`Overflow`](Self::Overflow)
/// * **Batch** — [`EmptyBatch`](Self::EmptyBatch),
///   [`BatchTooLarge`](Self::BatchTooLarge),
///   [`DuplicateStreamId`](Self::DuplicateStreamId),
///   [`LengthMismatch`](Self::LengthMismatch),
///   [`InvalidStreamContract`](Self::InvalidStreamContract)
#[contracterror]
#[derive(Copy, Clone, Debug, Eq, PartialEq)]
#[repr(u32)]
pub enum Error {
    // --- Initialization ---
    /// Contract has not been initialized via `init`.
    NotInitialized = 1,
    /// `init` has already been called; cannot re-initialize.
    AlreadyInitialized = 2,

    // --- Authorization ---
    /// Caller is not the registered admin.
    Unauthorized = 3,
    /// Only the registered stream contract may call this entry point.
    CallerNotStreamContract = 4,

    // --- Admin rotation ---
    /// The admin address is the zero address or the contract itself; installing
    /// either would permanently lock all admin-gated operations.
    InvalidNewAdmin = 5,
    /// `accept_admin` was called but no rotation proposal is pending.
    NoPendingAdmin = 6,

    // --- Clock state ---
    /// `record_pause` called while the global clock is already paused.
    AlreadyPaused = 7,
    /// `record_resume` called while the global clock is not paused.
    NotPaused = 8,
    /// The stream ID provided does not exist in the registry.
    StreamNotFound = 9,

    // --- Arithmetic ---
    /// A checked arithmetic operation overflowed or underflowed.
    Overflow = 10,

    // --- Batch ---
    /// Batch contained no stream IDs.
    EmptyBatch = 11,
    /// Batch exceeded `MAX_BATCH_SIZE`.
    BatchTooLarge = 12,
    /// Batch contained a duplicate stream ID.
    DuplicateStreamId = 13,
    // --- Configuration / batch ---
    /// The stream contract address is the zero address or the contract itself;
    /// installing either would route every stream-only call to an unusable caller.
    InvalidStreamContract = 15,
    /// The two parallel vectors passed to `batch_settle` have different lengths.
    LengthMismatch = 14,
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every variant paired with its ABI-stable discriminant.
    const ALL_VARIANTS: [(Error, u32); 15] = [
        (Error::NotInitialized, 1),
        (Error::AlreadyInitialized, 2),
        (Error::Unauthorized, 3),
        (Error::CallerNotStreamContract, 4),
        (Error::InvalidNewAdmin, 5),
        (Error::NoPendingAdmin, 6),
        (Error::AlreadyPaused, 7),
        (Error::NotPaused, 8),
        (Error::StreamNotFound, 9),
        (Error::Overflow, 10),
        (Error::EmptyBatch, 11),
        (Error::BatchTooLarge, 12),
        (Error::DuplicateStreamId, 13),
        (Error::LengthMismatch, 14),
        (Error::InvalidStreamContract, 15),
    ];

    #[test]
    fn discriminants_are_stable_and_unique() {
        for (variant, expected) in ALL_VARIANTS.iter() {
            assert_eq!(*variant as u32, *expected);
        }
        // No two variants may share a discriminant.
        for (i, (a, _)) in ALL_VARIANTS.iter().enumerate() {
            for (b, _) in ALL_VARIANTS.iter().skip(i + 1) {
                assert_ne!(a as u32, b as u32);
            }
        }
    }

    #[test]
    fn discriminants_are_non_zero() {
        // Zero is reserved by Soroban for success; no error may use it.
        for (variant, _) in ALL_VARIANTS.iter() {
            assert_ne!(*variant as u32, 0);
        }
    }

    #[test]
    fn copy_and_clone_preserve_variant() {
        for (variant, _) in ALL_VARIANTS.iter() {
            let copied = *variant;
            let cloned = variant.clone();
            assert_eq!(copied, *variant);
            assert_eq!(cloned, *variant);
        }
    }

    #[test]
    fn equality_distinguishes_variants() {
        assert_eq!(Error::NotInitialized, Error::NotInitialized);
        assert_ne!(Error::NotInitialized, Error::AlreadyInitialized);
        assert_ne!(Error::AlreadyPaused, Error::NotPaused);
        assert_ne!(Error::LengthMismatch, Error::InvalidStreamContract);
    }

    #[test]
    fn debug_formatting_is_non_empty() {
        for (variant, _) in ALL_VARIANTS.iter() {
            let rendered = format!("{:?}", variant);
            assert!(!rendered.is_empty());
        }
    }

    #[test]
    fn boundary_discriminants_are_contiguous_except_appended_variant() {
        // 1..=13 are contiguous; 14 (LengthMismatch) and 15
        // (InvalidStreamContract) were appended without renumbering.
        let mut seen: [bool; 16] = [false; 16];
        for (variant, _) in ALL_VARIANTS.iter() {
            let code = *variant as u32;
            assert!(code >= 1 && code <= 15);
            assert!(!seen[code as usize], "duplicate discriminant {}", code);
            seen[code as usize] = true;
        }
        for code in 1..=15 {
            assert!(seen[code], "missing discriminant {}", code);
        }
    }
}
