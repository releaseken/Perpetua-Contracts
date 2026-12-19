use soroban_sdk::{contracttype, Address};

/// Bitmask constants for which operations a delegate is permitted to perform.
///
/// Pass one constant or OR several together when calling [`crate::FluxoraStream::grant_delegate`].
/// New bits may be added; existing values are stable ABI.
///
/// # Example
/// ```ignore
/// // Grant a delegate permission to withdraw and top up a stream.
/// let ops = op::WITHDRAW | op::TOP_UP;
/// ```
pub mod op {
    /// Permission to withdraw vested tokens from the stream (recipient-side).
    pub const WITHDRAW: u32 = 1 << 0;
    /// Permission to cancel the stream (sender-side).
    pub const CANCEL: u32 = 1 << 1;
    /// Permission to pause the stream (sender-side).
    pub const PAUSE: u32 = 1 << 2;
    /// Permission to resume a paused stream (sender-side).
    pub const RESUME: u32 = 1 << 3;
    /// Permission to top up the stream's deposited balance (sender-side).
    pub const TOP_UP: u32 = 1 << 4;
    /// Permission to transfer the recipient role to a new address (recipient-side).
    pub const TRANSFER_RECIPIENT: u32 = 1 << 5;

    /// Union of every currently-defined op bit.
    ///
    /// Used by [`crate::FluxoraStream::grant_delegate`] to reject grants that
    /// set unknown bits (bits 6–31). Any bit outside this mask is undefined and
    /// would silently create a grant with no enforcement meaning; rejecting such
    /// grants now prevents surprise when new bits are assigned in the future.
    ///
    /// **Versioning rule:** when a new op constant is added above, `ALL` must be
    /// updated in the same commit to include it.
    pub const ALL: u32 = WITHDRAW | CANCEL | PAUSE | RESUME | TOP_UP | TRANSFER_RECIPIENT;
}

/// Bitmask constants for the immutable [`Stream`] behavior flags.
///
/// All three bits are fixed at creation and never mutate. Packing them into a
/// single SDK-supported integer keeps one bit for each of `cancellable`,
/// `pausable` and `transferable`, shrinking the serialized `Stream` entry in
/// persistent storage by two fields.
pub mod flag {
    /// Stream may be cancelled by its sender.
    pub const CANCELLABLE: u32 = 1 << 0;
    /// Stream may be paused and resumed by its sender.
    pub const PAUSABLE: u32 = 1 << 1;
    /// Stream recipient may be transferred by the current recipient.
    pub const TRANSFERABLE: u32 = 1 << 2;
    /// Union of all defined bits; any other bit set is invalid.
    pub const ALL: u32 = CANCELLABLE | PAUSABLE | TRANSFERABLE;
}

/// A delegation grant stored in persistent storage.
///
/// Scoped to one `(stream_id, delegate)` pair. The grantor is implied by which
/// bits are set: sender-side ops (`CANCEL`, `PAUSE`, `RESUME`, `TOP_UP`) can
/// only be granted by the sender; recipient-side ops (`WITHDRAW`,
/// `TRANSFER_RECIPIENT`) can only be granted by the recipient.
///
/// # Invariants
/// - `ops` must be a non-zero subset of [`op::ALL`]; unknown bits are rejected
///   at grant time.
/// - `expires_at`, when `Some(t)`, is a Unix timestamp; once the ledger clock
///   reaches `t` the grant is treated as expired and the delegate's calls fail
///   authorization.
#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct DelegateGrant {
    /// Bitmask of [`op`] constants the delegate may invoke.
    pub ops: u32,
    /// Unix seconds after which this grant is no longer valid.
    /// `None` means the grant never expires on its own.
    pub expires_at: Option<u64>,
}

/// Lifecycle state of a stream.
///
/// `Cancelled` and `Depleted` are both terminal and both imply
/// `withdrawable == 0` will eventually hold, but they are kept distinct so the
/// indexer can tell "drained to completion" apart from "sender clawed back the
/// unvested remainder". `Cancelled` is sticky: a cancelled stream that is
/// subsequently drained to zero stays `Cancelled` rather than becoming
/// `Depleted`.
///
/// # State transitions
/// - `Active` → `Paused` (sender pauses, requires [`flag::PAUSABLE`])
/// - `Paused` → `Active` (sender resumes)
/// - `Active` | `Paused` → `Cancelled` (sender cancels, requires [`flag::CANCELLABLE`])
/// - `Active` → `Depleted` (recipient withdraws the full vested amount)
///
/// Terminal states (`Cancelled`, `Depleted`) accept no further transitions.
#[contracttype]
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum StreamStatus {
    /// Stream is accruing and withdrawals are permitted.
    Active = 0,
    /// Stream accrual clock is frozen; withdrawals of already-vested funds remain permitted.
    Paused = 1,
    /// Sender cancelled the stream; unvested remainder was clawed back. Terminal.
    Cancelled = 2,
    /// Recipient withdrew the full vested amount. Terminal.
    Depleted = 3,
}

impl StreamStatus {
    /// Returns `true` if this status is terminal (`Cancelled` or `Depleted`).
    ///
    /// # Contract
    /// - Pure predicate: performs no storage access and cannot fail.
    /// - Terminal states accept no further lifecycle transitions; callers must
    ///   guard state-mutating operations (pause, resume, cancel, top-up) with
    ///   this check and return an error when it is `true`.
    /// - Withdrawals may still be attempted on a terminal stream only to drain
    ///   any remaining vested balance; once drained, `withdrawable == 0`.
    ///
    /// # Example
    /// ```ignore
    /// if stream.status.is_terminal() {
    ///     // reject pause/resume/cancel/top-up
    /// }
    /// ```
    pub fn is_terminal(&self) -> bool {
        matches!(self, StreamStatus::Cancelled | StreamStatus::Depleted)
    }
}

/// A single payment stream.
///
/// One entry per stream lives in persistent storage under
/// `crate::types::DataKey::Stream`. There is deliberately no per-user index
/// anywhere on chain — see the module docs on `lib.rs` for why.
///
/// # Invariants
/// - `end_time > start_time` and `start_time <= cliff_time <= end_time`.
/// - `flags` contains only bits from [`flag::ALL`] (see [`Stream::flags_valid`]).
/// - `withdrawn <= deposited`; on cancel `deposited` is reduced to the vested
///   amount at cancellation time.
/// - `paused_at.is_some()` iff `status == StreamStatus::Paused`.
/// - `paused_total` is monotonically non-decreasing.
///
/// # Authorization
/// - Sender-side operations (cancel, pause, resume, top-up) require the
///   `sender` to authenticate, or a delegate holding the matching [`op`] bit.
/// - Recipient-side operations (withdraw, transfer recipient) require the
///   `recipient` to authenticate (see [`Stream::require_recipient_auth`]), or a
///   delegate holding the matching [`op`] bit.
#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Stream {
    /// Address that funded the stream and may cancel/pause/top up.
    pub sender: Address,
    /// Address entitled to withdraw vested tokens.
    pub recipient: Address,
    /// SEP-41 token contract. One token per stream; never changes.
    pub token: Address,
    /// Total ever deposited, including top-ups. Reduced to `vested` on cancel.
    pub deposited: i128,
    /// Total ever withdrawn by the recipient.
    pub withdrawn: i128,
    /// Unix seconds. May be in the past (backdated vesting is legitimate) or
    /// in the future (a scheduled stream). No bound on skew: the ledger
    /// timestamp is the only clock on chain, and well-formedness (`end > start`,
    /// `cliff` within `[start, end]`) is the whole validation. See
    /// [`crate::FluxoraStream::create_stream`].
    pub start_time: u64,
    /// Unix seconds. Strictly greater than `start_time` at creation.
    pub end_time: u64,
    /// Unix seconds in `[start_time, end_time]`. Equals `start_time` when there
    /// is no cliff. Gates withdrawal; does not delay accrual.
    pub cliff_time: u64,
    /// Fixed at creation, never mutable. Packed bitmask of [`flag`]:
    /// `CANCELLABLE | PAUSABLE | TRANSFERABLE`. One SDK-supported integer for
    /// all three behavior flags instead of three bool fields. See [`Stream::cancellable`]
    /// / [`Stream::pausable`] / [`Stream::transferable`].
    pub flags: u32,
    /// `Some(t)` while paused: the instant the accrual clock froze.
    pub paused_at: Option<u64>,
    /// Cumulative seconds spent paused, excluding any in-progress pause.
    pub paused_total: u64,
    /// Current lifecycle state; see [`StreamStatus`].
    pub status: StreamStatus,
}

impl Stream {
    /// Returns `true` if the sender is permitted to cancel this stream.
    ///
    /// # Contract
    /// - Pure predicate over the immutable `flags` bitmask; cannot fail and
    ///   performs no storage access.
    /// - Reflects only the creation-time [`flag::CANCELLABLE`] bit. It does
    ///   **not** check the current [`StreamStatus`]; callers must separately
    ///   reject cancellation when [`StreamStatus::is_terminal`] is `true`.
    /// - Authorization: cancellation itself requires the `sender` to
    ///   authenticate (or a delegate holding [`op::CANCEL`]); this predicate
    ///   performs no authorization.
    ///
    /// # Example
    /// ```ignore
    /// if stream.cancellable() && !stream.status.is_terminal() {
    ///     // sender may cancel
    /// }
    /// ```
    pub fn cancellable(&self) -> bool {
        self.flags & flag::CANCELLABLE != 0
    }

    /// Returns `true` if the sender is permitted to pause and resume this stream.
    ///
    /// # Contract
    /// - Pure predicate over the immutable `flags` bitmask; cannot fail and
    ///   performs no storage access.
    /// - Reflects only the creation-time [`flag::PAUSABLE`] bit. It does not
    ///   check [`StreamStatus`]; callers must reject pause/resume on terminal
    ///   streams and reject pause when already paused.
    /// - Authorization: pause/resume require the `sender` to authenticate (or
    ///   a delegate holding [`op::PAUSE`] / [`op::RESUME`]); this predicate
    ///   performs no authorization.
    pub fn pausable(&self) -> bool {
        self.flags & flag::PAUSABLE != 0
    }

    /// Returns `true` if the current recipient is permitted to transfer its
    /// claim to a new recipient.
    ///
    /// # Contract
    /// - Pure predicate over the immutable `flags` bitmask; cannot fail and
    ///   performs no storage access.
    /// - Reflects only the creation-time [`flag::TRANSFERABLE`] bit. It does
    ///   not check [`StreamStatus`]; callers must reject transfers on terminal
    ///   streams.
    /// - Authorization: the transfer itself requires the current `recipient`
    ///   to authenticate (or a delegate holding [`op::TRANSFER_RECIPIENT`]);
    ///   this predicate performs no authorization.
    pub fn transferable(&self) -> bool {
        self.flags & flag::TRANSFERABLE != 0
    }

    /// Returns `true` if `flags` carries only defined bits from [`flag::ALL`].
    ///
    /// # Contract
    /// - `const fn`: usable in compile-time contexts; cannot fail.
    /// - Any bit outside [`flag::ALL`] (bits 3–31) makes this return `false`.
    ///   Creation paths must reject such values rather than persisting them.
    #[allow(dead_code)]
    pub const fn flags_valid(flags: u32) -> bool {
        flags & !flag::ALL == 0
    }

    /// Builds the packed `flags` integer from the three creation-time booleans.
    ///
    /// # Contract
    /// - Pure function; cannot fail. The result always satisfies
    ///   [`Stream::flags_valid`].
    /// - Bit layout matches [`flag`]: `cancellable` → bit 0, `pausable` → bit 1,
    ///   `transferable` → bit 2.
    pub fn flags_from_parts(cancellable: bool, pausable: bool, transferable: bool) -> u32 {
        u32::from(cancellable) | (u32::from(pausable) << 1) | (u32::from(transferable) << 2)
    }

    /// Enforces the recipient-only withdrawal policy.
    ///
    /// This is the sole authorization gate for withdrawals. A stream has no
    /// first-class delegate: no one other than the recipient may authorize an
    /// outgoing payment. This method must be called at the top of `withdraw`
    /// (and any other recipient-only operation) before any state changes.
    ///
    /// The recipient is authenticated via Soroban's authentication framework.
    /// When the recipient is a contract, the recipient itself decides whether
    /// to allow the caller to proceed (for example, by implementing
    /// `__check_auth`); the stream contract does not define a separate
    /// delegation mechanism.
    ///
    /// # Failure modes
    /// - Panics (aborts the transaction) if the recipient's authentication
    ///   check fails. Callers must not perform state changes before invoking
    ///   this method.
    pub fn require_recipient_auth(&self) {
        self.recipient.require_auth();
    }
}

/// Storage keys.
///
/// `NextStreamId` lives in instance storage (tiny, shares the contract's TTL).
/// `Stream(id)` entries live in persistent storage with independent TTLs.
/// `Delegate(stream_id, delegate)` entries live in persistent storage, scoped
/// to the stream they were issued for.
///
/// There is no `Config` key: with no admin, no fees and no upgradeability
/// (all explicit non-goals), the contract has nothing to configure.
#[contracttype]
#[repr(u32)]
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum DataKey {
    /// Instance storage. Monotonic counter, next id to hand out.
    /// Incremented only on successful stream creation.
    NextStreamId = 0,
    /// Instance storage. Number of streams successfully created.
    /// Incremented only in the same transaction as `NextStreamId` and the
    /// corresponding `Stream(id)` entry.
    StreamCount = 1,
    /// Persistent storage. One entry per stream.
    Stream(u64) = 2,
    /// Persistent storage. One entry per (stream_id, delegate) pair.
    Delegate(u64, Address) = 3,
}
