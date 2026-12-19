//! Event definitions for the pause-clock contract.
//!
//! Every state change emits exactly one event. The static topic is derived by
//! the SDK from the struct name in snake_case form. `#[topic]` on a field puts
//! it into the indexed topic vector, allowing server-side filtering.
//!
//! Discriminants and topic layout are ABI. Additive change (a new field
//! appended at the end) is compatible; reordering, removing, or renaming a
//! field is a breaking change.
//!
//! # Topic inventory (must remain unique)
//!
//! | struct name            | topic[0]            |
//! |------------------------|---------------------|
//! | `ClockPaused`          | `clock_paused`      |
//! | `ClockResumed`         | `clock_resumed`     |
//! | `StreamPauseTotaled`   | `stream_pause_totaled` |
//! | `TtlExtended`          | `ttl_extended`      |
//! | `AdminTransferProposed`| `admin_transfer_proposed` |
//! | `AdminTransferred`     | `admin_transferred` |

use soroban_sdk::{contractevent, Address, Env};

/// The global clock was paused.
#[contractevent]
pub struct ClockPaused {
    #[topic]
    pub paused_at: u64,
    pub cycle_count: u64,
}

/// The global clock was resumed. `paused_duration` is the interval just
/// absorbed; `paused_total` is the cumulative figure after this resume.
#[contractevent]
pub struct ClockResumed {
    #[topic]
    pub resumed_at: u64,
    pub paused_duration: u64,
    pub paused_total: u64,
    pub cycle_count: u64,
}

/// A per-stream cumulative paused total was updated (called once per stream
/// per batch-claim settlement).
#[contractevent]
pub struct StreamPauseTotaled {
    #[topic]
    pub stream_id: u64,
    pub paused_total: u64,
}

/// A persistent entry's TTL was extended by the keeper path.
#[contractevent]
pub struct TtlExtended {
    #[topic]
    pub stream_id: u64,
    pub extended_to_ledgers: u32,
}

/// Two-step admin rotation: a successor was nominated.
#[contractevent]
pub struct AdminTransferProposed {
    #[topic]
    pub current: Address,
    #[topic]
    pub pending: Address,
}

/// Two-step admin rotation: the successor accepted and took over.
#[contractevent]
pub struct AdminTransferred {
    #[topic]
    pub previous: Address,
    #[topic]
    pub new: Address,
}

// ---------------------------------------------------------------------------
// Emission helpers
// ---------------------------------------------------------------------------

pub fn clock_paused(env: &Env, paused_at: u64, cycle_count: u64) {
    ClockPaused {
        paused_at,
        cycle_count,
    }
    .publish(env);
}

pub fn clock_resumed(
    env: &Env,
    resumed_at: u64,
    paused_duration: u64,
    paused_total: u64,
    cycle_count: u64,
) {
    ClockResumed {
        resumed_at,
        paused_duration,
        paused_total,
        cycle_count,
    }
    .publish(env);
}

pub fn stream_pause_totaled(env: &Env, stream_id: u64, paused_total: u64) {
    StreamPauseTotaled {
        stream_id,
        paused_total,
    }
    .publish(env);
}

pub fn ttl_extended(env: &Env, stream_id: u64, extended_to_ledgers: u32) {
    TtlExtended {
        stream_id,
        extended_to_ledgers,
    }
    .publish(env);
}

#[cfg(test)]
mod tests {
    use super::*;
    use soroban_sdk::testutils::Events as _;
    use soroban_sdk::{symbol_short, IntoVal, Symbol, TryFromVal, Val};

    fn last_event(env: &Env) -> (Address, soroban_sdk::Vec<Val>, Val) {
        let events = env.events().all();
        assert!(!events.is_empty(), "expected at least one emitted event");
        events.last().unwrap()
    }

    #[test]
    fn clock_paused_emits_expected_event() {
        let env = Env::default();
        clock_paused(&env, 100, 7);

        let (contract, topics, data) = last_event(&env);
        assert_eq!(contract, env.current_contract_address());
        assert_eq!(topics.len(), 2);
        assert_eq!(
            Symbol::try_from_val(&env, &topics.get(0).unwrap()).unwrap(),
            symbol_short!("clock_paused")
        );
        assert_eq!(
            u64::try_from_val(&env, &topics.get(1).unwrap()).unwrap(),
            100
        );
        let payload: (u64,) = TryFromVal::try_from_val(&env, &data).unwrap();
        assert_eq!(payload.0, 7);
    }

    #[test]
    fn clock_paused_accepts_boundary_values() {
        let env = Env::default();
        clock_paused(&env, 0, 0);
        let (_, topics, data) = last_event(&env);
        assert_eq!(
            u64::try_from_val(&env, &topics.get(1).unwrap()).unwrap(),
            0
        );
        let payload: (u64,) = TryFromVal::try_from_val(&env, &data).unwrap();
        assert_eq!(payload.0, 0);

        clock_paused(&env, u64::MAX, u64::MAX);
        let (_, topics, data) = last_event(&env);
        assert_eq!(
            u64::try_from_val(&env, &topics.get(1).unwrap()).unwrap(),
            u64::MAX
        );
        let payload: (u64,) = TryFromVal::try_from_val(&env, &data).unwrap();
        assert_eq!(payload.0, u64::MAX);
    }

    #[test]
    fn clock_resumed_emits_expected_event() {
        let env = Env::default();
        clock_resumed(&env, 250, 50, 150, 3);

        let (contract, topics, data) = last_event(&env);
        assert_eq!(contract, env.current_contract_address());
        assert_eq!(topics.len(), 2);
        assert_eq!(
            Symbol::try_from_val(&env, &topics.get(0).unwrap()).unwrap(),
            symbol_short!("clock_resumed")
        );
        assert_eq!(
            u64::try_from_val(&env, &topics.get(1).unwrap()).unwrap(),
            250
        );
        let payload: (u64, u64, u64) = TryFromVal::try_from_val(&env, &data).unwrap();
        assert_eq!(payload, (50, 150, 3));
    }

    #[test]
    fn clock_resumed_accepts_boundary_values() {
        let env = Env::default();
        clock_resumed(&env, 0, 0, 0, 0);
        let (_, topics, data) = last_event(&env);
        assert_eq!(
            u64::try_from_val(&env, &topics.get(1).unwrap()).unwrap(),
            0
        );
        let payload: (u64, u64, u64) = TryFromVal::try_from_val(&env, &data).unwrap();
        assert_eq!(payload, (0, 0, 0));

        clock_resumed(&env, u64::MAX, u64::MAX, u64::MAX, u64::MAX);
        let (_, topics, data) = last_event(&env);
        assert_eq!(
            u64::try_from_val(&env, &topics.get(1).unwrap()).unwrap(),
            u64::MAX
        );
        let payload: (u64, u64, u64) = TryFromVal::try_from_val(&env, &data).unwrap();
        assert_eq!(payload, (u64::MAX, u64::MAX, u64::MAX));
    }

    #[test]
    fn stream_pause_totaled_emits_expected_event() {
        let env = Env::default();
        stream_pause_totaled(&env, 42, 900);

        let (contract, topics, data) = last_event(&env);
        assert_eq!(contract, env.current_contract_address());
        assert_eq!(topics.len(), 2);
        assert_eq!(
            Symbol::try_from_val(&env, &topics.get(0).unwrap()).unwrap(),
            symbol_short!("stream_pause_totaled")
        );
        assert_eq!(
            u64::try_from_val(&env, &topics.get(1).unwrap()).unwrap(),
            42
        );
        let payload: (u64,) = TryFromVal::try_from_val(&env, &data).unwrap();
        assert_eq!(payload.0, 900);
    }

    #[test]
    fn stream_pause_totaled_accepts_boundary_values() {
        let env = Env::default();
        stream_pause_totaled(&env, 0, 0);
        let (_, topics, data) = last_event(&env);
        assert_eq!(
            u64::try_from_val(&env, &topics.get(1).unwrap()).unwrap(),
            0
        );
        let payload: (u64,) = TryFromVal::try_from_val(&env, &data).unwrap();
        assert_eq!(payload.0, 0);

        stream_pause_totaled(&env, u64::MAX, u64::MAX);
        let (_, topics, data) = last_event(&env);
        assert_eq!(
            u64::try_from_val(&env, &topics.get(1).unwrap()).unwrap(),
            u64::MAX
        );
        let payload: (u64,) = TryFromVal::try_from_val(&env, &data).unwrap();
        assert_eq!(payload.0, u64::MAX);
    }

    #[test]
    fn ttl_extended_emits_expected_event() {
        let env = Env::default();
        ttl_extended(&env, 7, 120_960);

        let (contract, topics, data) = last_event(&env);
        assert_eq!(contract, env.current_contract_address());
        assert_eq!(topics.len(), 2);
        assert_eq!(
            Symbol::try_from_val(&env, &topics.get(0).unwrap()).unwrap(),
            symbol_short!("ttl_extended")
        );
        assert_eq!(
            u64::try_from_val(&env, &topics.get(1).unwrap()).unwrap(),
            7
        );
        let payload: (u32,) = TryFromVal::try_from_val(&env, &data).unwrap();
        assert_eq!(payload.0, 120_960);
    }

    #[test]
    fn ttl_extended_accepts_boundary_values() {
        let env = Env::default();
        ttl_extended(&env, 0, 0);
        let (_, topics, data) = last_event(&env);
        assert_eq!(
            u64::try_from_val(&env, &topics.get(1).unwrap()).unwrap(),
            0
        );
        let payload: (u32,) = TryFromVal::try_from_val(&env, &data).unwrap();
        assert_eq!(payload.0, 0);

        ttl_extended(&env, u64::MAX, u32::MAX);
        let (_, topics, data) = last_event(&env);
        assert_eq!(
            u64::try_from_val(&env, &topics.get(1).unwrap()).unwrap(),
            u64::MAX
        );
        let payload: (u32,) = TryFromVal::try_from_val(&env, &data).unwrap();
        assert_eq!(payload.0, u32::MAX);
    }

    #[test]
    fn each_helper_emits_exactly_one_event() {
        let env = Env::default();
        clock_paused(&env, 1, 1);
        assert_eq!(env.events().all().len(), 1);
        clock_resumed(&env, 2, 1, 1, 1);
        assert_eq!(env.events().all().len(), 2);
        stream_pause_totaled(&env, 3, 1);
        assert_eq!(env.events().all().len(), 3);
        ttl_extended(&env, 4, 1);
        assert_eq!(env.events().all().len(), 4);
    }

    #[test]
    fn topic_names_are_distinct() {
        let env = Env::default();
        clock_paused(&env, 1, 1);
        clock_resumed(&env, 2, 1, 1, 1);
        stream_pause_totaled(&env, 3, 1);
        ttl_extended(&env, 4, 1);

        let events = env.events().all();
        let mut names: soroban_sdk::Vec<Symbol> = soroban_sdk::Vec::new(&env);
        for i in 0..events.len() {
            let (_, topics, _) = events.get(i).unwrap();
            let name = Symbol::try_from_val(&env, &topics.get(0).unwrap()).unwrap();
            assert!(!names.contains(&name), "duplicate topic name emitted");
            names.push_back(name);
        }
        assert_eq!(names.len(), 4);
    }

    #[test]
    fn payload_rejects_wrong_type() {
        let env = Env::default();
        clock_paused(&env, 1, 2);
        let (_, _, data) = last_event(&env);
        // The payload is a tuple of u64; decoding as a mismatched shape fails.
        let decoded: Result<(u64, u64), _> = TryFromVal::try_from_val(&env, &data);
        assert!(decoded.is_err());
    }

    #[test]
    fn topic_rejects_wrong_type() {
        let env = Env::default();
        clock_paused(&env, 1, 2);
        let (_, topics, _) = last_event(&env);
        // The indexed topic is a u64; decoding it as a Symbol fails.
        let decoded: Result<Symbol, _> = TryFromVal::try_from_val(&env, &topics.get(1).unwrap());
        assert!(decoded.is_err());
    }

    #[test]
    fn admin_events_emit_expected_topics() {
        let env = Env::default();
        let current = Address::generate(&env);
        let pending = Address::generate(&env);
        AdminTransferProposed { current, pending }.publish(&env);

        let (_, topics, _) = last_event(&env);
        assert_eq!(topics.len(), 3);
        assert_eq!(
            Symbol::try_from_val(&env, &topics.get(0).unwrap()).unwrap(),
            symbol_short!("admin_transfer_proposed")
        );

        let previous = Address::generate(&env);
        let new = Address::generate(&env);
        AdminTransferred { previous, new }.publish(&env);
        let (_, topics, _) = last_event(&env);
        assert_eq!(topics.len(), 3);
        assert_eq!(
            Symbol::try_from_val(&env, &topics.get(0).unwrap()).unwrap(),
            symbol_short!("admin_transferred")
        );
    }
}
