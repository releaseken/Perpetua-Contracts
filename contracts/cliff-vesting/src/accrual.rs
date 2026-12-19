//! Pure accrual arithmetic for cliff-vesting schedules.
//!
//! All functions are free of side effects: no `Env`, no storage, no host
//! calls.  Every computation is derived fresh from the schedule at call time
//! (non-incremental) so conservation is exact and truncation errors never
//! accumulate.
//!
//! # Issue #404 — optimizing loop deserialization
//!
//! These functions are called from the batch entry points inside tight loops.
//! They operate only on the already-deserialized `VestingSchedule` struct,
//! meaning each batch item pays deserialization exactly once (at the
//! `load_schedule` / `peek_schedule` call site) and then executes pure integer
//! arithmetic in subsequent loop iterations.  No re-deserialization, no
//! redundant storage reads.
//!
//! # Rounding
//!
//! Integer division truncates toward zero (rounds down), always in the
//! beneficiary's disfavour.  The residue stays in the pool and returns to the
//! grantor on revoke, so the contract can never owe more than it holds.
//!
//! # Conservation identity
//!
//! `vested(now) + refundable(now) == deposited` is an algebraic identity, not
//! an approximation.  No dust term.

use crate::error::Error;
use crate::types::VestingSchedule;

/// Map wall-clock time to the schedule's own clock.
///
/// The schedule clock freezes while paused.  After a resume, `paused_total`
/// has absorbed the paused interval so the clock picks up exactly where it
/// stopped.
pub fn stream_time(schedule: &VestingSchedule, now: u64) -> u64 {
    let frozen_at = schedule.paused_at.unwrap_or(now);
    frozen_at.saturating_sub(schedule.paused_total)
}

/// Total schedule duration, in seconds.
pub fn duration(schedule: &VestingSchedule) -> u64 {
    schedule.end_time.saturating_sub(schedule.start_time)
}

/// Seconds of the schedule consumed at `now`, clamped to `[0, duration]`.
pub fn elapsed(schedule: &VestingSchedule, now: u64) -> u64 {
    let clock = stream_time(schedule, now);
    let capped = clock.min(schedule.end_time);
    capped.saturating_sub(schedule.start_time)
}

/// Whether the cliff gate has opened.
///
/// The cliff is evaluated against the **schedule clock**, not wall-clock time,
/// so a schedule paused across its cliff does not silently open while frozen.
pub fn cliff_reached(schedule: &VestingSchedule, now: u64) -> bool {
    stream_time(schedule, now) >= schedule.cliff_time
}

/// Total tokens vested at `now`.
///
/// # Formula
///
/// ```text
/// vested = 0                                          if cliff not reached
/// vested = deposited                                  if duration == 0  (post-revoke)
/// vested = deposited                                  if elapsed >= duration  (maturity)
/// vested = deposited * elapsed / duration             otherwise (round down)
/// ```
///
/// # Errors
///
/// Returns [`Error::Overflow`] if `deposited * elapsed` overflows `i128`.
/// `create_schedule` front-loads the same guard so a well-formed schedule in
/// storage cannot trigger this in practice.
pub fn vested(schedule: &VestingSchedule, now: u64) -> Result<i128, Error> {
    if !cliff_reached(schedule, now) {
        return Ok(0);
    }

    let total_duration = duration(schedule);
    if total_duration == 0 {
        // Post-revoke: schedule collapsed onto a single instant.
        // `deposited` has been rewritten to the vested amount at revoke time.
        return Ok(schedule.deposited);
    }

    let consumed = elapsed(schedule, now);
    if consumed >= total_duration {
        return Ok(schedule.deposited);
    }

    let numerator = schedule
        .deposited
        .checked_mul(consumed as i128)
        .ok_or(Error::Overflow)?;
    let raw = numerator
        .checked_div(total_duration as i128)
        .ok_or(Error::Overflow)?;

    // Clamp defensively.
    Ok(raw.min(schedule.deposited))
}

/// Tokens the beneficiary can withdraw right now: `vested(now) - withdrawn`.
///
/// Saturates at zero.
pub fn withdrawable(schedule: &VestingSchedule, now: u64) -> Result<i128, Error> {
    let v = vested(schedule, now)?;
    Ok(v.saturating_sub(schedule.withdrawn))
}

/// Unvested portion that returns to the grantor on revoke: `deposited - vested(now)`.
pub fn refundable(schedule: &VestingSchedule, now: u64) -> Result<i128, Error> {
    let v = vested(schedule, now)?;
    Ok(schedule.deposited.saturating_sub(v))
}

/// Outstanding contract liability for this schedule: `deposited - withdrawn`.
pub fn liability(schedule: &VestingSchedule) -> Result<i128, Error> {
    schedule
        .deposited
        .checked_sub(schedule.withdrawn)
        .ok_or(Error::Overflow)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn schedule(
        start_time: u64,
        end_time: u64,
        cliff_time: u64,
        deposited: i128,
    ) -> VestingSchedule {
        VestingSchedule {
            start_time,
            end_time,
            cliff_time,
            deposited,
            withdrawn: 0,
            paused_at: None,
            paused_total: 0,
        }
    }

    #[test]
    fn stream_time_uses_wall_clock_when_not_paused() {
        let s = schedule(100, 200, 150, 1_000);
        assert_eq!(stream_time(&s, 123), 123);
    }

    #[test]
    fn stream_time_freezes_at_paused_at() {
        let mut s = schedule(100, 200, 150, 1_000);
        s.paused_at = Some(140);
        assert_eq!(stream_time(&s, 999), 140);
    }

    #[test]
    fn stream_time_subtracts_paused_total() {
        let mut s = schedule(100, 200, 150, 1_000);
        s.paused_at = Some(140);
        s.paused_total = 30;
        assert_eq!(stream_time(&s, 999), 110);
    }

    #[test]
    fn stream_time_saturates_when_paused_total_exceeds_frozen_at() {
        let mut s = schedule(100, 200, 150, 1_000);
        s.paused_at = Some(10);
        s.paused_total = 50;
        assert_eq!(stream_time(&s, 999), 0);
    }

    #[test]
    fn duration_is_end_minus_start() {
        let s = schedule(100, 250, 150, 1_000);
        assert_eq!(duration(&s), 150);
    }

    #[test]
    fn duration_zero_when_end_equals_start() {
        let s = schedule(100, 100, 100, 1_000);
        assert_eq!(duration(&s), 0);
    }

    #[test]
    fn duration_saturates_when_end_before_start() {
        let s = schedule(200, 100, 150, 1_000);
        assert_eq!(duration(&s), 0);
    }

    #[test]
    fn elapsed_before_start_is_zero() {
        let s = schedule(100, 200, 150, 1_000);
        assert_eq!(elapsed(&s, 50), 0);
    }

    #[test]
    fn elapsed_at_start_is_zero() {
        let s = schedule(100, 200, 150, 1_000);
        assert_eq!(elapsed(&s, 100), 0);
    }

    #[test]
    fn elapsed_midway() {
        let s = schedule(100, 200, 150, 1_000);
        assert_eq!(elapsed(&s, 150), 50);
    }

    #[test]
    fn elapsed_clamps_at_duration() {
        let s = schedule(100, 200, 150, 1_000);
        assert_eq!(elapsed(&s, 500), 100);
    }

    #[test]
    fn elapsed_respects_pause() {
        let mut s = schedule(100, 200, 150, 1_000);
        s.paused_at = Some(140);
        s.paused_total = 20;
        // stream_time = 140 - 20 = 120; elapsed = 120 - 100 = 20
        assert_eq!(elapsed(&s, 999), 20);
    }

    #[test]
    fn cliff_not_reached_before_cliff() {
        let s = schedule(100, 200, 150, 1_000);
        assert!(!cliff_reached(&s, 149));
    }

    #[test]
    fn cliff_reached_exactly_at_cliff() {
        let s = schedule(100, 200, 150, 1_000);
        assert!(cliff_reached(&s, 150));
    }

    #[test]
    fn cliff_reached_after_cliff() {
        let s = schedule(100, 200, 150, 1_000);
        assert!(cliff_reached(&s, 175));
    }

    #[test]
    fn cliff_uses_schedule_clock_when_paused() {
        let mut s = schedule(100, 200, 150, 1_000);
        s.paused_at = Some(140);
        // Wall clock is past cliff, but schedule clock is frozen at 140.
        assert!(!cliff_reached(&s, 999));
    }

    #[test]
    fn vested_zero_before_cliff() {
        let s = schedule(100, 200, 150, 1_000);
        assert_eq!(vested(&s, 149).unwrap(), 0);
    }

    #[test]
    fn vested_at_cliff_rounds_down() {
        let s = schedule(100, 200, 150, 1_000);
        // elapsed = 50, duration = 100 -> 500
        assert_eq!(vested(&s, 150).unwrap(), 500);
    }

    #[test]
    fn vested_at_maturity_returns_deposited() {
        let s = schedule(100, 200, 150, 1_000);
        assert_eq!(vested(&s, 200).unwrap(), 1_000);
        assert_eq!(vested(&s, 999).unwrap(), 1_000);
    }

    #[test]
    fn vested_zero_duration_returns_deposited() {
        let s = schedule(100, 100, 100, 1_000);
        assert_eq!(vested(&s, 100).unwrap(), 1_000);
    }

    #[test]
    fn vested_truncates_toward_zero() {
        let s = schedule(0, 3, 0, 10);
        // elapsed = 1, duration = 3 -> 10 * 1 / 3 = 3
        assert_eq!(vested(&s, 1).unwrap(), 3);
    }

    #[test]
    fn vested_overflow_returns_overflow_error() {
        let s = schedule(0, 10, 0, i128::MAX);
        // deposited * elapsed overflows i128.
        assert_eq!(vested(&s, 5), Err(Error::Overflow));
    }

    #[test]
    fn withdrawable_subtracts_withdrawn() {
        let mut s = schedule(100, 200, 150, 1_000);
        s.withdrawn = 200;
        // vested at 150 = 500; withdrawable = 300
        assert_eq!(withdrawable(&s, 150).unwrap(), 300);
    }

    #[test]
    fn withdrawable_saturates_at_zero() {
        let mut s = schedule(100, 200, 150, 1_000);
        s.withdrawn = 900;
        assert_eq!(withdrawable(&s, 150).unwrap(), 0);
    }

    #[test]
    fn refundable_is_deposited_minus_vested() {
        let s = schedule(100, 200, 150, 1_000);
        assert_eq!(refundable(&s, 150).unwrap(), 500);
    }

    #[test]
    fn refundable_zero_at_maturity() {
        let s = schedule(100, 200, 150, 1_000);
        assert_eq!(refundable(&s, 200).unwrap(), 0);
    }

    #[test]
    fn liability_is_deposited_minus_withdrawn() {
        let mut s = schedule(100, 200, 150, 1_000);
        s.withdrawn = 250;
        assert_eq!(liability(&s).unwrap(), 750);
    }

    #[test]
    fn liability_overflow_when_withdrawn_exceeds_deposited() {
        let mut s = schedule(100, 200, 150, 1_000);
        s.withdrawn = 2_000;
        assert_eq!(liability(&s), Err(Error::Overflow));
    }

    #[test]
    fn conservation_identity_holds() {
        let s = schedule(100, 200, 150, 1_000);
        for now in [0u64, 100, 149, 150, 175, 200, 500] {
            let v = vested(&s, now).unwrap();
            let r = refundable(&s, now).unwrap();
            assert_eq!(v + r, s.deposited);
        }
    }
}
