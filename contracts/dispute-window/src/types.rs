use soroban_sdk::{contracttype, Address};

// ---------------------------------------------------------------------------
// Enumerations
// ---------------------------------------------------------------------------

/// Lifecycle state of a [`Claim`] entry.
///
/// Discriminants are part of the XDR-serialised ABI.  Append new variants at
/// the end; never renumber or remove existing ones.
///
/// # State transitions
///
/// ```text
/// Pending --(arbiter approves)--> Approved --(claimant withdraws)--> Settled
/// Pending --(arbiter denies)----> Denied
/// ```
///
/// `Settled` and `Denied` are terminal: no further transition is permitted.
///
/// # Invariants
///
/// - A claim is created in [`ClaimStatus::Pending`] by `claim_submitted()`.
/// - Only the arbiter may move a claim out of `Pending`.
/// - Only the claimant may move an `Approved` claim to `Settled`.
#[contracttype]
#[derive(Copy, Clone, Debug, Eq, PartialEq)]
pub enum ClaimStatus {
    /// Submitted by the claimant; not yet reviewed by the arbiter.
    Pending = 0,
    /// The arbiter approved the claim; the claimant may withdraw.
    Approved = 1,
    /// The arbiter denied the claim; no withdrawal is possible.
    Denied = 2,
    /// The claimant withdrew the approved amount; terminal.
    Settled = 3,
}

/// Lifecycle state of the dispute window itself.
///
/// Discriminants are part of the XDR-serialised ABI.  Append new variants at
/// the end; never renumber or remove existing ones.
///
/// # State transitions
///
/// ```text
/// Pending --(admin opens)--> Open --(deadline / admin closes)--> Closed
/// Closed  --(arbiter finalises)--> Finalised
/// ```
///
/// # Invariants
///
/// - `Open` is the only state in which new claims are accepted.
/// - `Finalised` is terminal; no claims may be submitted, approved, denied,
///   or withdrawn once the window is finalised.
/// - The window may only be opened by the configured admin and only from
///   [`WindowStatus::Pending`].
#[contracttype]
#[derive(Copy, Clone, Debug, Eq, PartialEq)]
pub enum WindowStatus {
    /// `init` was called but `open` has not yet been called.
    Pending = 0,
    /// The window is open and accepting claims.
    Open = 1,
    /// The deadline has passed or `close` was called by the admin.
    Closed = 2,
    /// The arbiter has finalised all decisions; no further changes allowed.
    Finalised = 3,
}

// ---------------------------------------------------------------------------
// Persistent record types
// ---------------------------------------------------------------------------

/// A single claim lodged against a stream inside the dispute window.
///
/// Stored as a persistent entry keyed by `DataKey::Claim(window_id, stream_id)`.
/// Every field except `status` and `arbiter_note` is set at claim submission and
/// is never mutated by later operations; only the arbiter's decision columns
/// change after submission.
///
/// # Invariants
///
/// - `claimed_amount > 0` at submission.
/// - `approved_amount == 0` while `status == ClaimStatus::Pending`.
/// - `approved_amount <= claimed_amount` once approved.
/// - `arbiter_note` is `None` until the arbiter acts.
/// - `submitted_at` is the ledger timestamp of the `claim_submitted()` call.
///
/// # Errors
///
/// A claim is never constructed for a stream that already has a claim in the
/// current window; the submission entry point rejects duplicates before this
/// record is written.
#[contracttype]
#[derive(Clone, Debug)]
pub struct Claim {
    /// The claimant (expected to match the stream's recipient).
    pub claimant: Address,
    /// The stream being claimed against.
    pub stream_id: u64,
    /// Amount the claimant asserts is withdrawable.  Must be positive.
    pub claimed_amount: i128,
    /// Ledger timestamp at which the claim was submitted.
    pub submitted_at: u64,
    /// Current lifecycle state.
    pub status: ClaimStatus,
    /// Optional free-text note written by the arbiter when approving or
    /// denying.  `None` until the arbiter acts.  Stored on-chain for
    /// observability and indexer parity.
    pub arbiter_note: Option<soroban_sdk::String>,
    /// Amount the arbiter approved.  Zero until approved; may differ from
    /// `claimed_amount` if the arbiter partially approves.
    pub approved_amount: i128,
}

/// Per-window configuration record.
///
/// Written atomically by `init`/`open` and read by every entry-point guard.
/// Never partially updated: each setter rewrites the entire struct.
///
/// # Invariants
///
/// - `open_time == 0` while `status == WindowStatus::Pending`.
/// - `deadline > open_time` once the window has been opened.
/// - `admin` is the sole authority for opening/closing the window and rotating
///   the arbiter; `arbiter` is the sole authority for claim decisions.
/// - `stream_contract` is immutable for the lifetime of the window.
///
/// # Errors
///
/// Entry points that read this record fail if it has not been initialised
/// (i.e. `DataKey::Config` is absent).
#[contracttype]
#[derive(Clone, Debug)]
pub struct WindowConfig {
    /// Admin address: the only party that may open/close the window and rotate
    /// the arbiter.
    pub admin: Address,
    /// Stream contract address used for all cross-contract calls.
    pub stream_contract: Address,
    /// The arbiter: the only party that may approve or deny claims.
    pub arbiter: Address,
    /// Ledger timestamp at which the window was opened.  Zero before `open`.
    pub open_time: u64,
    /// Deadline (ledger timestamp) after which no new claims are accepted.
    pub deadline: u64,
    /// Current lifecycle state.
    pub status: WindowStatus,
}

// ---------------------------------------------------------------------------
// Storage key enumeration
// ---------------------------------------------------------------------------

/// Every storage key used by the dispute-window contract.
///
/// Explicit integer discriminants prevent accidental slot collisions if Rust
/// ever reorders the variants during refactoring (the same precaution as the
/// governance contract's `DataKey`).
///
/// # Invariants
///
/// - `Config` is stored in instance storage and is written exactly once by
///   `init` (then updated atomically by admin setters).
/// - `Claim(stream_id)` is stored in persistent storage; at most one claim
///   exists per `stream_id` for the lifetime of the window.
///
/// # Errors
///
/// Reading a key that has never been written returns `None` from the storage
/// layer; callers must treat that as an uninitialised-state error rather than
/// a default value.
#[contracttype]
pub enum DataKey {
    /// The window configuration blob (instance storage).
    Config = 0,
    /// A single claim record (persistent storage, keyed by stream id).
    ///
    /// There is one claim per stream per window.  Using `stream_id` directly
    /// as part of the key is intentional: the dispute window is scoped to a
    /// single deployment, so no additional window-id dimension is needed in
    /// the key.
    Claim(u64) = 1,
}

#[cfg(test)]
mod tests {
    use super::*;
    use soroban_sdk::{testutils::Address as _, Env, String};

    #[test]
    fn claim_status_discriminants_are_stable() {
        assert_eq!(ClaimStatus::Pending as u32, 0);
        assert_eq!(ClaimStatus::Approved as u32, 1);
        assert_eq!(ClaimStatus::Denied as u32, 2);
        assert_eq!(ClaimStatus::Settled as u32, 3);
    }

    #[test]
    fn claim_status_equality_and_copy() {
        let s = ClaimStatus::Pending;
        let copied = s;
        assert_eq!(s, copied);
        assert_ne!(ClaimStatus::Pending, ClaimStatus::Approved);
        assert_ne!(ClaimStatus::Approved, ClaimStatus::Denied);
        assert_ne!(ClaimStatus::Denied, ClaimStatus::Settled);
    }

    #[test]
    fn window_status_discriminants_are_stable() {
        assert_eq!(WindowStatus::Pending as u32, 0);
        assert_eq!(WindowStatus::Open as u32, 1);
        assert_eq!(WindowStatus::Closed as u32, 2);
        assert_eq!(WindowStatus::Finalised as u32, 3);
    }

    #[test]
    fn window_status_equality_and_copy() {
        let s = WindowStatus::Open;
        let copied = s;
        assert_eq!(s, copied);
        assert_ne!(WindowStatus::Pending, WindowStatus::Open);
        assert_ne!(WindowStatus::Open, WindowStatus::Closed);
        assert_ne!(WindowStatus::Closed, WindowStatus::Finalised);
    }

    #[test]
    fn claim_construction_defaults_and_boundaries() {
        let env = Env::default();
        let claimant = Address::generate(&env);

        // Boundary: zero stream id, zero timestamp, zero approved amount.
        let claim = Claim {
            claimant: claimant.clone(),
            stream_id: 0,
            claimed_amount: 1,
            submitted_at: 0,
            status: ClaimStatus::Pending,
            arbiter_note: None,
            approved_amount: 0,
        };
        assert_eq!(claim.claimant, claimant);
        assert_eq!(claim.stream_id, 0);
        assert_eq!(claim.claimed_amount, 1);
        assert_eq!(claim.submitted_at, 0);
        assert_eq!(claim.status, ClaimStatus::Pending);
        assert!(claim.arbiter_note.is_none());
        assert_eq!(claim.approved_amount, 0);

        // Boundary: max u64 stream id and timestamp, max i128 amount.
        let max_claim = Claim {
            claimant: claimant.clone(),
            stream_id: u64::MAX,
            claimed_amount: i128::MAX,
            submitted_at: u64::MAX,
            status: ClaimStatus::Approved,
            arbiter_note: Some(String::from_str(&env, "ok")),
            approved_amount: i128::MAX,
        };
        assert_eq!(max_claim.stream_id, u64::MAX);
        assert_eq!(max_claim.claimed_amount, i128::MAX);
        assert_eq!(max_claim.submitted_at, u64::MAX);
        assert_eq!(max_claim.status, ClaimStatus::Approved);
        assert_eq!(max_claim.approved_amount, i128::MAX);
        assert!(max_claim.arbiter_note.is_some());
    }

    #[test]
    fn claim_clone_preserves_all_fields() {
        let env = Env::default();
        let claimant = Address::generate(&env);
        let claim = Claim {
            claimant: claimant.clone(),
            stream_id: 42,
            claimed_amount: 1_000,
            submitted_at: 123,
            status: ClaimStatus::Denied,
            arbiter_note: Some(String::from_str(&env, "denied")),
            approved_amount: 0,
        };
        let cloned = claim.clone();
        assert_eq!(cloned.claimant, claim.claimant);
        assert_eq!(cloned.stream_id, claim.stream_id);
        assert_eq!(cloned.claimed_amount, claim.claimed_amount);
        assert_eq!(cloned.submitted_at, claim.submitted_at);
        assert_eq!(cloned.status, claim.status);
        assert_eq!(cloned.arbiter_note, claim.arbiter_note);
        assert_eq!(cloned.approved_amount, claim.approved_amount);
    }

    #[test]
    fn window_config_construction_and_boundaries() {
        let env = Env::default();
        let admin = Address::generate(&env);
        let stream_contract = Address::generate(&env);
        let arbiter = Address::generate(&env);

        let cfg = WindowConfig {
            admin: admin.clone(),
            stream_contract: stream_contract.clone(),
            arbiter: arbiter.clone(),
            open_time: 0,
            deadline: 0,
            status: WindowStatus::Pending,
        };
        assert_eq!(cfg.admin, admin);
        assert_eq!(cfg.stream_contract, stream_contract);
        assert_eq!(cfg.arbiter, arbiter);
        assert_eq!(cfg.open_time, 0);
        assert_eq!(cfg.deadline, 0);
        assert_eq!(cfg.status, WindowStatus::Pending);

        let max_cfg = WindowConfig {
            admin,
            stream_contract,
            arbiter,
            open_time: u64::MAX,
            deadline: u64::MAX,
            status: WindowStatus::Finalised,
        };
        assert_eq!(max_cfg.open_time, u64::MAX);
        assert_eq!(max_cfg.deadline, u64::MAX);
        assert_eq!(max_cfg.status, WindowStatus::Finalised);
    }

    #[test]
    fn data_key_variants_and_boundaries() {
        let config = DataKey::Config;
        let claim_zero = DataKey::Claim(0);
        let claim_max = DataKey::Claim(u64::MAX);

        // Distinct variants must not compare equal.
        assert_ne!(config, claim_zero);
        assert_ne!(claim_zero, claim_max);
        // Same variant with same payload compares equal.
        assert_eq!(DataKey::Claim(7), DataKey::Claim(7));
        assert_ne!(DataKey::Claim(7), DataKey::Claim(8));
    }
}
