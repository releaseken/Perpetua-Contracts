//! Precision-safe fractional withdrawal and fee accrual mathematics.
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

use crate::error::Error;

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
) -> Result<FractionalSplit, Error> {
    if total < 0 {
        return Err(Error::InvalidAmount);
    }
    if denominator <= 0 {
        return Err(Error::InvalidConfig);
    }
    if numerator < 0 || numerator > denominator {
        return Err(Error::InvalidConfig);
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

    let high = q.checked_mul(numerator).ok_or(Error::Overflow)?;
    let low = r.checked_mul(numerator).ok_or(Error::Overflow)?;
    let low_div = low / denominator;

    let payout = high.checked_add(low_div).ok_or(Error::Overflow)?;
    let remainder = total.checked_sub(payout).ok_or(Error::Overflow)?;

    Ok(FractionalSplit { payout, remainder })
}

/// Calculate proportional split in basis points (1 bps = 0.01%, 10,000 bps = 100%).
pub fn calculate_bps_payout(total: i128, bps: u32) -> Result<FractionalSplit, Error> {
    if bps > 10_000 {
        return Err(Error::InvalidConfig);
    }
    let numerator = i128::try_from(bps).map_err(|_| Error::Overflow)?;
    calculate_fractional_payout(total, numerator, 10_000)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fractional_happy_path_exact_division() {
        let split = calculate_fractional_payout(1000, 1, 4).unwrap();
        assert_eq!(split, FractionalSplit { payout: 250, remainder: 750 });
        assert_eq!(split.payout + split.remainder, 1000);
    }

    #[test]
    fn fractional_happy_path_floors_towards_zero() {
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
            Err(Error::InvalidAmount)
        );
    }

    #[test]
    fn fractional_rejects_zero_denominator() {
        assert_eq!(
            calculate_fractional_payout(100, 1, 0),
            Err(Error::InvalidConfig)
        );
    }

    #[test]
    fn fractional_rejects_negative_denominator() {
        assert_eq!(
            calculate_fractional_payout(100, 1, -2),
            Err(Error::InvalidConfig)
        );
    }

    #[test]
    fn fractional_rejects_negative_numerator() {
        assert_eq!(
            calculate_fractional_payout(100, -1, 2),
            Err(Error::InvalidConfig)
        );
    }

    #[test]
    fn fractional_rejects_numerator_greater_than_denominator() {
        assert_eq!(
            calculate_fractional_payout(100, 3, 2),
            Err(Error::InvalidConfig)
        );
    }

    #[test]
    fn fractional_large_total_no_intermediate_overflow() {
        // total * numerator would overflow i128, but decomposition avoids it.
        let total = i128::MAX;
        let split = calculate_fractional_payout(total, 1, 2).unwrap();
        assert_eq!(split.payout, total / 2);
        assert_eq!(split.remainder, total - total / 2);
        assert_eq!(split.payout + split.remainder, total);
    }

    #[test]
    fn fractional_conservation_invariant() {
        let cases = [(1, 1, 3), (7, 2, 5), (999, 333, 1000), (123_456, 7, 11)];
        for (total, num, den) in cases {
            let split = calculate_fractional_payout(total, num, den).unwrap();
            assert_eq!(split.payout + split.remainder, total);
            assert!(split.payout >= 0 && split.payout <= total);
            assert!(split.remainder >= 0 && split.remainder <= total);
        }
    }

    #[test]
    fn bps_happy_path() {
        let split = calculate_bps_payout(10_000, 2_500).unwrap();
        assert_eq!(split, FractionalSplit { payout: 2_500, remainder: 7_500 });
    }

    #[test]
    fn bps_zero_and_full_boundaries() {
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
    fn bps_zero_has_no_truncation() {
        assert_eq!(
            calculate_bps_payout(i128::MAX, 0).unwrap(),
            FractionalSplit {
                payout: 0,
                remainder: i128::MAX,
            }
        );
    }

    #[test]
    fn bps_rejects_above_ten_thousand() {
        assert_eq!(
            calculate_bps_payout(1_000, 10_001),
            Err(Error::InvalidConfig)
        );
        assert_eq!(
            calculate_bps_payout(1_000, u32::MAX),
            Err(Error::InvalidConfig)
        );
    }

    #[test]
    fn bps_rejects_negative_total() {
        assert_eq!(calculate_bps_payout(-1, 100), Err(Error::InvalidAmount));
    }

    #[test]
    fn bps_floors_fractional_result() {
        let split = calculate_bps_payout(1, 1).unwrap();
        assert_eq!(split, FractionalSplit { payout: 0, remainder: 1 });
    }
}
