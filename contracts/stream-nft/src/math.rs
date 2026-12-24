//! Precision-safe fractional stream withdrawal mathematics and defensive
//! timestamp/duration arithmetic for stream-nft.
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
//! `amount + remainder == total`
//!
//! Defensive math and checked arithmetic for timestamps and durations in stream-nft.
//!
//! # Boundary safety
//!
//! Provides overflow-safe timestamp, duration, and claim calculations near
//! boundary limits (`u64::MAX`, `i128::MAX`).
//!
//! # Authorization and security assumptions
//!
//! Every function in this module is a pure, stateless helper: it performs no
//! storage reads/writes and enforces no authorization itself. Callers MUST
//! enforce access control (e.g. only the stream recipient may withdraw, only
//! the stream owner may cancel) before invoking these helpers, and MUST treat
//! the returned values as advisory inputs to their own state transitions.
//!
//! # Integrator sequence overview
//!
//! A typical vesting/withdrawal flow using this module:
//!
//! 1. Validate the stream window with [`checked_duration`] (rejects `end < start`).
//! 2. Compute the vested amount with [`compute_vested`], which internally uses
//!    [`cliff_reached`], [`elapsed`], and [`stream_time`].
//! 3. Derive the refundable balance with [`compute_refundable`].
//! 4. For partial withdrawals, split the withdrawable balance with
//!    [`calculate_fractional_payout`] or [`calculate_bps_payout`].
//!
//! ```ignore
//! // Example: vested amount for a 1000-token stream over 100s, no cliff/pause.
//! let vested = compute_vested(1_000, 0, 100, 0, 50, None, 0)?; // == 500
//! let refundable = compute_refundable(1_000, 0, 100, 0, 50, None, 0)?; // == 500
//! let split = calculate_bps_payout(vested, 2_500)?; // 25% payout, exact remainder
//! ```

use crate::Error;

/// Safely compute the duration between `start` and `end`.
///
/// # Parameters
/// - `start`: stream start timestamp (inclusive), in ledger time units.
/// - `end`: stream end timestamp (exclusive), in ledger time units.
///
/// # Returns
/// The non-negative duration `end - start` on success.
///
/// # Errors
/// Returns [`Error::ArithmeticOverflow`] if `end < start` (an inverted or
/// malformed stream window). The subtraction is additionally checked so that
/// no arithmetic can panic.
///
/// # Invariants
/// On `Ok(d)`, `start + d == end` and `d <= u64::MAX`.
///
/// # Authorization
/// Pure helper; performs no authorization. Callers must validate the stream
/// window before persisting or trusting it.
#[inline]
pub fn checked_duration(start: u64, end: u64) -> Result<u64, Error> {
    if end < start {
        return Err(Error::ArithmeticOverflow);
    }
    end.checked_sub(start).ok_or(Error::ArithmeticOverflow)
}

/// Safely compute the effective stream time given a ledger timestamp, an
/// optional pause instant, and the cumulative paused duration.
///
/// # Parameters
/// - `now`: current ledger timestamp.
/// - `paused_at`: if `Some(t)`, the stream is currently paused and effective
///   time is frozen at `t`; if `None`, the stream is running and effective
///   time tracks `now`.
/// - `paused_total`: cumulative time already spent paused; must be the sum of
///   all completed pause intervals (excluding any currently active pause).
///
/// # Returns
/// The effective (pause-adjusted) stream time. If `paused_at` is `Some(t)`,
/// returns `t.saturating_sub(paused_total)`; otherwise returns
/// `now.saturating_sub(paused_total)`.
///
/// # Errors
/// This function is infallible and never panics. Underflow is clamped to `0`
/// via saturating subtraction, so a misconfigured `paused_total` larger than
/// the reference timestamp yields `0` rather than wrapping.
///
/// # Invariants
/// - While paused, the result is constant regardless of advancing `now`.
/// - The result is monotonically non-decreasing as `now` advances while
///   unpaused, and never exceeds the reference timestamp.
///
/// # Authorization
/// Pure helper; performs no authorization. Callers must ensure `paused_total`
/// is only updated by authorized pause/resume transitions.
#[inline]
pub fn stream_time(now: u64, paused_at: Option<u64>, paused_total: u64) -> u64 {
    let reference = paused_at.unwrap_or(now);
    reference.saturating_sub(paused_total)
}

/// Safely compute elapsed vesting time from `start` up to `now`, clamped to
/// the stream window `[start, end]`.
///
/// # Parameters
/// - `start`: stream start timestamp.
/// - `end`: stream end timestamp; must satisfy `end >= start` for meaningful
///   results (an inverted window yields `0`).
/// - `now`: current ledger timestamp.
/// - `paused_at`: optional active pause instant (see [`stream_time`]).
/// - `paused_total`: cumulative paused duration (see [`stream_time`]).
///
/// # Returns
/// The elapsed vesting time in `[0, end - start]`. Returns `0` when effective
/// stream time is at or before `start`, and clamps at `end` once the stream
/// has fully elapsed.
///
/// # Errors
/// This function is infallible and never panics; all arithmetic is saturating.
///
/// # Invariants
/// - `elapsed(...) <= end.saturating_sub(start)`.
/// - `elapsed` is monotonically non-decreasing in `now` while unpaused.
/// - Pausing freezes `elapsed` at its value at the pause instant.
///
/// # Authorization
/// Pure helper; performs no authorization.
#[inline]
pub fn elapsed(start: u64, end: u64, now: u64, paused_at: Option<u64>, paused_total: u64) -> u64 {
    let st = stream_time(now, paused_at, paused_total);
    if st <= start {
        0
    } else {
        st.min(end).saturating_sub(start)
    }
}

/// Check whether a cliff gate has been reached.
///
/// # Parameters
/// - `cliff_time`: the cliff timestamp; vesting is gated until effective
///   stream time reaches this value.
/// - `now`: current ledger timestamp.
/// - `paused_at`: optional active pause instant (see [`stream_time`]).
/// - `paused_total`: cumulative paused duration (see [`stream_time`]).
///
/// # Returns
/// `true` if the pause-adjusted effective stream time is greater than or equal
/// to `cliff_time`, otherwise `false`.
///
/// # Errors
/// This function is infallible and never panics.
///
/// # Invariants
/// - A cliff of `0` is always reached.
/// - While paused, the result cannot flip from `false` to `true` as `now`
///   advances, because effective time is frozen.
///
/// # Authorization
/// Pure helper; performs no authorization.
#[inline]
pub fn cliff_reached(cliff_time: u64, now: u64, paused_at: Option<u64>, paused_total: u64) -> bool {
    let st = stream_time(now, paused_at, paused_total);
    st >= cliff_time
}

/// Compute the vested amount under linear vesting with a cliff gate.
///
/// Uses checked arithmetic:
/// `vested = (deposited * elapsed) / duration`
///
/// # Parameters
/// - `deposited`: total deposited amount; non-positive values yield `0`.
/// - `start`, `end`: stream window; `end` must be `> start` for a non-zero
///   duration.
/// - `cliff`: cliff timestamp gating vesting (see [`cliff_reached`]).
/// - `now`: current ledger timestamp.
/// - `paused_at`, `paused_total`: pause state (see [`stream_time`]).
///
/// # Returns
/// The vested amount in `[0, deposited]`. Returns `0` before the cliff or
/// before `start`, and `deposited` once the stream has fully elapsed.
///
/// # Errors
/// Returns [`Error::ArithmeticOverflow`] on a zero-length window
/// (`start == end`), an inverted window (`end < start`), or integer overflow
/// during the proportional calculation.
///
/// # Invariants
/// - `0 <= vested <= deposited` for `deposited > 0`.
/// - `vested` is monotonically non-decreasing in `now` while unpaused.
///
/// # Authorization
/// Pure helper; performs no authorization. Callers must enforce withdrawal
/// authorization before using the result to transfer funds.
pub fn compute_vested(
    deposited: i128,
    start: u64,
    end: u64,
    cliff: u64,
    now: u64,
    paused_at: Option<u64>,
    paused_total: u64,
) -> Result<i128, Error> {
    if deposited <= 0 {
        return Ok(0);
    }
    let duration = checked_duration(start, end)?;
    if duration == 0 {
        return Err(Error::ArithmeticOverflow);
    }

    if !cliff_reached(cliff, now, paused_at, paused_total) {
        return Ok(0);
    }

    let el = elapsed(start, end, now, paused_at, paused_total);
    if el >= duration {
        return Ok(deposited);
    }

    let el_i128 = i128::from(el);
    let dur_i128 = i128::from(duration);

    let product = deposited
        .checked_mul(el_i128)
        .ok_or(Error::ArithmeticOverflow)?;
    let vested = product
        .checked_div(dur_i128)
        .ok_or(Error::ArithmeticOverflow)?;

    Ok(vested)
}

/// Compute the refundable amount: `deposited - vested`.
///
/// # Parameters
/// Same as [`compute_vested`].
///
/// # Returns
/// The unvested, refundable balance in `[0, deposited]`.
///
/// # Errors
/// Propagates any error from [`compute_vested`], and returns
/// [`Error::ArithmeticOverflow`] if the subtraction overflows.
///
/// # Invariants
/// On `Ok(r)`, `r + compute_vested(...)? == deposited`.
///
/// # Authorization
/// Pure helper; performs no authorization. Callers must enforce cancellation
/// authorization before refunding.
pub fn compute_refundable(
    deposited: i128,
    start: u64,
    end: u64,
    cliff: u64,
    now: u64,
    paused_at: Option<u64>,
    paused_total: u64,
) -> Result<i128, Error> {
    let vested = compute_vested(deposited, start, end, cliff, now, paused_at, paused_total)?;
    deposited
        .checked_sub(vested)
        .ok_or(Error::ArithmeticOverflow)
}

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
/// # Parameters
/// - `total`: withdrawable balance; must be `>= 0`.
/// - `numerator`: fraction numerator; must satisfy `0 <= numerator <= denominator`.
/// - `denominator`: fraction denominator; must be `> 0`.
///
/// # Returns
/// A [`FractionalSplit`] with `payout` and `remainder`.
///
/// # Errors
/// - [`Error::InvalidAmount`] if `total < 0`.
/// - [`Error::ZeroDenominator`] if `denominator <= 0`.
/// - [`Error::InvalidFraction`] if `numerator < 0` or `numerator > denominator`.
/// - [`Error::ArithmeticOverflow`] if any intermediate multiplication/addition
///   overflows.
///
/// # Guaranteed properties
/// 1. `payout + remainder == total` (exact conservation, no loss of dust/residue).
/// 2. `0 <= payout <= total`.
/// 3. `0 <= remainder <= total`.
/// 4. No intermediate overflow for `total <= i128::MAX`.
///
/// # Authorization
/// Pure helper; performs no authorization. Callers must enforce withdrawal
/// authorization before transferring `payout`.
pub fn calculate_fractional_payout(
    total: i128,
    numerator: i128,
    denominator: i128,
) -> Result<FractionalSplit, Error> {
    if total < 0 {
        return Err(Error::InvalidAmount);
    }
    if denominator <= 0 {
        return Err(Error::ZeroDenominator);
    }
    if numerator < 0 || numerator > denominator {
        return Err(Error::InvalidFraction);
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

    let high = q.checked_mul(numerator).ok_or(Error::ArithmeticOverflow)?;
    let low = r.checked_mul(numerator).ok_or(Error::ArithmeticOverflow)?;
    let low_div = low / denominator;

    let payout = high.checked_add(low_div).ok_or(Error::ArithmeticOverflow)?;
    let remainder = total
        .checked_sub(payout)
        .ok_or(Error::ArithmeticOverflow)?;

    Ok(FractionalSplit { payout, remainder })
}

/// Calculate a proportional split in basis points (1 bps = 0.01%, 10,000 bps = 100%).
///
/// # Parameters
/// - `total`: withdrawable balance; must be `>= 0`.
/// - `bps`: fraction in basis points; must be `<= 10_000`.
///
/// # Returns
/// A [`FractionalSplit`] equivalent to
/// `calculate_fractional_payout(total, bps as i128, 10_000)`.
///
/// # Errors
/// - [`Error::InvalidFraction`] if `bps > 10_000`.
/// - Any error returned by [`calculate_fractional_payout`].
///
/// # Authorization
/// Pure helper; performs no authorization. Callers must enforce withdrawal
/// authorization before transferring `payout`.
pub fn calculate_bps_payout(total: i128, bps: u32) -> Result<FractionalSplit, Error> {
    if bps > 10_000 {
        return Err(Error::InvalidFraction);
    }
    calculate_fractional_payout(total, bps as i128, 10_000)
}
