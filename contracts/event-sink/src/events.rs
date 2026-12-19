//! Structured ledger events emitted by the Perpetua event-sink.
//!
//! Each helper wraps `env.events().publish(...)` with a stable topic tuple so
//! off-chain indexers can subscribe to a single contract and decode typed
//! records without monitoring every protocol contract individually.

use soroban_sdk::{Address, Bytes, Env, Symbol};

/// Emitted when a registered emitter successfully deposits an entry.
///
/// Topic: `("entry_accepted", source_contract)`
/// Data: `(entry_id, topic, sequence, payload)`
pub fn entry_accepted(
    env: &Env,
    entry_id: u64,
    source_contract: Address,
    topic: Symbol,
    sequence: u64,
    payload: Bytes,
) {
    let topics = (Symbol::new(env, "entry_accepted"), source_contract);
    env.events()
        .publish(&topics, &(entry_id, topic, sequence, payload));
}

/// Emitted when the admin registers a new emitter contract.
///
/// Topic: `("emitter_registered", emitter)`
/// Data: `()`
pub fn emitter_registered(env: &Env, emitter: Address) {
    let topics = (Symbol::new(env, "emitter_registered"), emitter);
    env.events().publish(&topics, &());
}

/// Emitted when the admin deregisters an emitter contract.
///
/// Topic: `("emitter_deregistered", emitter)`
/// Data: `()`
pub fn emitter_deregistered(env: &Env, emitter: Address) {
    let topics = (Symbol::new(env, "emitter_deregistered"), emitter);
    env.events().publish(&topics, &());
}

/// Emitted when the admin toggles the sink's `accepting` flag.
///
/// Topic: `("sink_toggled",)`
/// Data: `accepting`
pub fn sink_toggled(env: &Env, accepting: bool) {
    let topics = (Symbol::new(env, "sink_toggled"),);
    env.events().publish(&topics, &accepting);
}

#[cfg(test)]
mod tests {
    use super::*;
    use soroban_sdk::testutils::Events as _;
    use soroban_sdk::{vec, IntoVal, Symbol, Val};

    fn addr(env: &Env, seed: u8) -> Address {
        Address::generate(env)
    }

    #[test]
    fn entry_accepted_emits_expected_event() {
        let env = Env::default();
        let source = addr(&env, 1);
        let topic = Symbol::new(&env, "transfer");
        let payload = Bytes::from_slice(&env, b"hello");

        entry_accepted(&env, 7, source.clone(), topic.clone(), 3, payload.clone());

        let events = env.events().all();
        assert_eq!(events.len(), 1);
        let (contract, topics, data) = events.get(0).unwrap();
        assert_eq!(contract, env.current_contract_address());
        let expected_topics: soroban_sdk::Vec<Val> =
            (Symbol::new(&env, "entry_accepted"), source).into_val(&env);
        assert_eq!(topics, expected_topics);
        let expected_data: Val = (7u64, topic, 3u64, payload).into_val(&env);
        assert_eq!(data, expected_data);
    }

    #[test]
    fn entry_accepted_handles_boundary_values() {
        let env = Env::default();
        let source = addr(&env, 2);
        let topic = Symbol::new(&env, "t");
        let payload = Bytes::new(&env);

        entry_accepted(&env, 0, source.clone(), topic.clone(), 0, payload.clone());

        let events = env.events().all();
        assert_eq!(events.len(), 1);
        let (_, topics, data) = events.get(0).unwrap();
        let expected_topics: soroban_sdk::Vec<Val> =
            (Symbol::new(&env, "entry_accepted"), source).into_val(&env);
        assert_eq!(topics, expected_topics);
        let expected_data: Val = (0u64, topic, 0u64, payload).into_val(&env);
        assert_eq!(data, expected_data);
    }

    #[test]
    fn entry_accepted_handles_max_u64_values() {
        let env = Env::default();
        let source = addr(&env, 3);
        let topic = Symbol::new(&env, "max");
        let payload = Bytes::from_slice(&env, b"x");

        entry_accepted(
            &env,
            u64::MAX,
            source.clone(),
            topic.clone(),
            u64::MAX,
            payload.clone(),
        );

        let events = env.events().all();
        assert_eq!(events.len(), 1);
        let (_, _, data) = events.get(0).unwrap();
        let expected_data: Val = (u64::MAX, topic, u64::MAX, payload).into_val(&env);
        assert_eq!(data, expected_data);
    }

    #[test]
    fn emitter_registered_emits_expected_event() {
        let env = Env::default();
        let emitter = addr(&env, 4);

        emitter_registered(&env, emitter.clone());

        let events = env.events().all();
        assert_eq!(events.len(), 1);
        let (contract, topics, data) = events.get(0).unwrap();
        assert_eq!(contract, env.current_contract_address());
        let expected_topics: soroban_sdk::Vec<Val> =
            (Symbol::new(&env, "emitter_registered"), emitter).into_val(&env);
        assert_eq!(topics, expected_topics);
        let expected_data: Val = ().into_val(&env);
        assert_eq!(data, expected_data);
    }

    #[test]
    fn emitter_deregistered_emits_expected_event() {
        let env = Env::default();
        let emitter = addr(&env, 5);

        emitter_deregistered(&env, emitter.clone());

        let events = env.events().all();
        assert_eq!(events.len(), 1);
        let (contract, topics, data) = events.get(0).unwrap();
        assert_eq!(contract, env.current_contract_address());
        let expected_topics: soroban_sdk::Vec<Val> =
            (Symbol::new(&env, "emitter_deregistered"), emitter).into_val(&env);
        assert_eq!(topics, expected_topics);
        let expected_data: Val = ().into_val(&env);
        assert_eq!(data, expected_data);
    }

    #[test]
    fn sink_toggled_emits_true_and_false() {
        let env = Env::default();

        sink_toggled(&env, true);
        sink_toggled(&env, false);

        let events = env.events().all();
        assert_eq!(events.len(), 2);

        let (_, topics_true, data_true) = events.get(0).unwrap();
        let expected_topics: soroban_sdk::Vec<Val> =
            (Symbol::new(&env, "sink_toggled"),).into_val(&env);
        assert_eq!(topics_true, expected_topics);
        let expected_true: Val = true.into_val(&env);
        assert_eq!(data_true, expected_true);

        let (_, topics_false, data_false) = events.get(1).unwrap();
        assert_eq!(topics_false, expected_topics);
        let expected_false: Val = false.into_val(&env);
        assert_eq!(data_false, expected_false);
    }

    #[test]
    fn events_are_distinct_per_emitter() {
        let env = Env::default();
        let a = addr(&env, 6);
        let b = addr(&env, 7);

        emitter_registered(&env, a.clone());
        emitter_registered(&env, b.clone());

        let events = env.events().all();
        assert_eq!(events.len(), 2);
        let (_, topics_a, _) = events.get(0).unwrap();
        let (_, topics_b, _) = events.get(1).unwrap();
        assert_ne!(topics_a, topics_b);
    }
}
