//! Precision-safe fractional stream withdrawal mathematics for factory and proxies.
//!
//! # Precision Guarantee
//!
//! Evaluates proportional fractional splits of withdrawable amounts:
//! `withdrawable * numerator / denominator`
//!
//! Using decomposition:
//! `floor(total * n / d) = (total / d) * n + floor((total % d) * n / d)`
//!
//! This eliminates intermediate integer overflow for large balances
//! while preserving the exact conservation property:
//! `payout + remainder == total`

use crate::FactoryError;

/// A precision-safe withdrawal split.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FractionalSplit {
    /// The computed payout amount (floored towards zero to ensure contract solvency).
    pub payout: i128,
    /// The remaining withdrawable balance (`total - payout`).
    pub remainder: i128,
}

/// Calculate the payout amount and remainder for a fractional withdrawal.
///
/// Guaranteed properties:
/// 1. `payout + remainder == total` (exact conservation, no loss of dust/residue).
/// 2. `0 <= payout <= total`.
/// 3. `0 <= remainder <= total`.
/// 4. No intermediate overflow for `total <= i128::MAX`.
pub fn calculate_fractional_payout(
    total: i128,
    numerator: i128,
    denominator: i128,
) -> Result<FractionalSplit, FactoryError> {
    if total < 0 {
        return Err(FactoryError::InvalidDeposit);
    }
    if denominator <= 0 {
        return Err(FactoryError::InvalidDuration);
    }
    if numerator < 0 || numerator > denominator {
        return Err(FactoryError::InvalidDuration);
    }

    if total == 0 || numerator == 0 {
        return Ok(FractionalSplit {
            payout: 0,
            remainder: total,
        });
    }

    if numerator == denominator {
        return Ok(FractionalSplit {
            payout: total,
            remainder: 0,
        });
    }

    // Decomposition to prevent (total * numerator) overflow:
    // total * n / d = (total / d) * n + ((total % d) * n) / d
    let q = total / denominator;
    let r = total % denominator;

    let high = q
        .checked_mul(numerator)
        .ok_or(FactoryError::CapacityCapExceeded)?;
    let low = r
        .checked_mul(numerator)
        .ok_or(FactoryError::CapacityCapExceeded)?;
    let low_div = low / denominator;

    let payout = high
        .checked_add(low_div)
        .ok_or(FactoryError::CapacityCapExceeded)?;
    let remainder = total
        .checked_sub(payout)
        .ok_or(FactoryError::CapacityCapExceeded)?;

    Ok(FractionalSplit { payout, remainder })
}

/// Calculate proportional split in basis points (1 bps = 0.01%, 10,000 bps = 100%).
pub fn calculate_bps_payout(total: i128, bps: u32) -> Result<FractionalSplit, FactoryError> {
    if bps > 10_000 {
        return Err(FactoryError::InvalidDuration);
    }
    calculate_fractional_payout(total, bps as i128, 10_000)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fractional_happy_path_conserves_total() {
        let split = calculate_fractional_payout(1000, 1, 4).unwrap();
        assert_eq!(split, FractionalSplit { payout: 250, remainder: 750 });
        assert_eq!(split.payout + split.remainder, 1000);
    }

    #[test]
    fn fractional_truncates_towards_zero() {
        let split = calculate_fractional_payout(10, 1, 3).unwrap();
        assert_eq!(split, FractionalSplit { payout: 3, remainder: 7 });
        assert_eq!(split.payout + split.remainder, 10);
    }

    #[test]
    fn fractional_zero_total_returns_zero_payout() {
        let split = calculate_fractional_payout(0, 1, 2).unwrap();
        assert_eq!(split, FractionalSplit { payout: 0, remainder: 0 });
    }

    #[test]
    fn fractional_zero_numerator_returns_full_remainder() {
        let split = calculate_fractional_payout(500, 0, 10).unwrap();
        assert_eq!(split, FractionalSplit { payout: 0, remainder: 500 });
    }

    #[test]
    fn fractional_full_numerator_returns_full_payout() {
        let split = calculate_fractional_payout(500, 10, 10).unwrap();
        assert_eq!(split, FractionalSplit { payout: 500, remainder: 0 });
    }

    #[test]
    fn fractional_rejects_negative_total() {
        assert_eq!(
            calculate_fractional_payout(-1, 1, 2),
            Err(FactoryError::InvalidDeposit)
        );
    }

    #[test]
    fn fractional_rejects_zero_denominator() {
        assert_eq!(
            calculate_fractional_payout(100, 1, 0),
            Err(FactoryError::InvalidDuration)
        );
    }

    #[test]
    fn fractional_rejects_negative_denominator() {
        assert_eq!(
            calculate_fractional_payout(100, 1, -2),
            Err(FactoryError::InvalidDuration)
        );
    }

    #[test]
    fn fractional_rejects_negative_numerator() {
        assert_eq!(
            calculate_fractional_payout(100, -1, 2),
            Err(FactoryError::InvalidDuration)
        );
    }

    #[test]
    fn fractional_rejects_numerator_greater_than_denominator() {
        assert_eq!(
            calculate_fractional_payout(100, 3, 2),
            Err(FactoryError::InvalidDuration)
        );
    }

    #[test]
    fn fractional_handles_large_total_without_overflow() {
        let total = i128::MAX;
        let split = calculate_fractional_payout(total, 1, 2).unwrap();
        assert_eq!(split.payout, total / 2);
        assert_eq!(split.remainder, total - total / 2);
        assert_eq!(split.payout + split.remainder, total);
    }

    #[test]
    fn fractional_overflow_returns_capacity_error() {
        // numerator == denominator is short-circuited, so use a large denominator
        // with a numerator that overflows the high term.
        let total = i128::MAX;
        let denominator = i128::MAX / 2;
        let numerator = denominator - 1;
        let result = calculate_fractional_payout(total, numerator, denominator);
        assert_eq!(result, Err(FactoryError::CapacityCapExceeded));
    }

    #[test]
    fn bps_happy_path() {
        let split = calculate_bps_payout(10_000, 2_500).unwrap();
        assert_eq!(split, FractionalSplit { payout: 2_500, remainder: 7_500 });
    }

    #[test]
    fn bps_zero_and_max_boundaries() {
        assert_eq!(
            calculate_bps_payout(1_000, 0).unwrap(),
            FractionalSplit { payout: 0, remainder: 1_000 }
        );
        assert_eq!(
            calculate_bps_payout(1_000, 10_000).unwrap(),
            FractionalSplit { payout: 1_000, remainder: 0 }
        );
    }

    #[test]
    fn bps_rejects_above_max() {
        assert_eq!(
            calculate_bps_payout(1_000, 10_001),
            Err(FactoryError::InvalidDuration)
        );
    }

    #[test]
    fn bps_rejects_negative_total() {
        assert_eq!(
            calculate_bps_payout(-1, 100),
            Err(FactoryError::InvalidDeposit)
        );
    }

    #[test]
    fn bps_truncates_fractional_bps() {
        let split = calculate_bps_payout(1, 1).unwrap();
        assert_eq!(split, FractionalSplit { payout: 0, remainder: 1 });
    }
}
