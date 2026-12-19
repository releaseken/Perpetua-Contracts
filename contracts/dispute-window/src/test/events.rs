use soroban_sdk::{testutils::Address as _, Address, Env, Symbol};

use crate::events::{
    claim_submitted, window_closed, window_finalised, window_opened, ClaimSubmitted,
    WindowClosed, WindowFinalised, WindowOpened,
};

fn setup() -> (Env, Address) {
    let env = Env::default();
    let contract = Address::generate(&env);
    (env, contract)
}

#[test]
fn window_opened_emits_expected_event() {
    let (env, contract) = setup();
    let window_id = Symbol::new(&env, "win_1");
    let opened_at = 100u64;
    let closes_at = 200u64;

    window_opened(&env, &contract, &window_id, opened_at, closes_at);

    let events = env.events().all();
    assert_eq!(events.len(), 1);
    let (emitter, topics, data) = events.get(0).unwrap();
    assert_eq!(emitter, contract);
    assert_eq!(topics.len(), 1);
    let expected = WindowOpened {
        window_id: window_id.clone(),
        opened_at,
        closes_at,
    };
    let decoded: WindowOpened = soroban_sdk::FromVal::from_val(&env, &data);
    assert_eq!(decoded, expected);
}

#[test]
fn window_opened_boundary_equal_timestamps() {
    let (env, contract) = setup();
    let window_id = Symbol::new(&env, "win_eq");
    let ts = 42u64;

    window_opened(&env, &contract, &window_id, ts, ts);

    let events = env.events().all();
    assert_eq!(events.len(), 1);
    let (_, _, data) = events.get(0).unwrap();
    let decoded: WindowOpened = soroban_sdk::FromVal::from_val(&env, &data);
    assert_eq!(decoded.opened_at, ts);
    assert_eq!(decoded.closes_at, ts);
}

#[test]
fn window_closed_emits_expected_event() {
    let (env, contract) = setup();
    let window_id = Symbol::new(&env, "win_2");
    let closed_at = 300u64;

    window_closed(&env, &contract, &window_id, closed_at);

    let events = env.events().all();
    assert_eq!(events.len(), 1);
    let (emitter, _, data) = events.get(0).unwrap();
    assert_eq!(emitter, contract);
    let decoded: WindowClosed = soroban_sdk::FromVal::from_val(&env, &data);
    assert_eq!(
        decoded,
        WindowClosed {
            window_id: window_id.clone(),
            closed_at,
        }
    );
}

#[test]
fn window_closed_boundary_zero_timestamp() {
    let (env, contract) = setup();
    let window_id = Symbol::new(&env, "win_zero");

    window_closed(&env, &contract, &window_id, 0);

    let events = env.events().all();
    assert_eq!(events.len(), 1);
    let (_, _, data) = events.get(0).unwrap();
    let decoded: WindowClosed = soroban_sdk::FromVal::from_val(&env, &data);
    assert_eq!(decoded.closed_at, 0);
}

#[test]
fn window_finalised_emits_expected_event() {
    let (env, contract) = setup();
    let window_id = Symbol::new(&env, "win_3");
    let finalised_at = 400u64;

    window_finalised(&env, &contract, &window_id, finalised_at);

    let events = env.events().all();
    assert_eq!(events.len(), 1);
    let (emitter, _, data) = events.get(0).unwrap();
    assert_eq!(emitter, contract);
    let decoded: WindowFinalised = soroban_sdk::FromVal::from_val(&env, &data);
    assert_eq!(
        decoded,
        WindowFinalised {
            window_id: window_id.clone(),
            finalised_at,
        }
    );
}

#[test]
fn window_finalised_boundary_max_timestamp() {
    let (env, contract) = setup();
    let window_id = Symbol::new(&env, "win_max");
    let finalised_at = u64::MAX;

    window_finalised(&env, &contract, &window_id, finalised_at);

    let events = env.events().all();
    assert_eq!(events.len(), 1);
    let (_, _, data) = events.get(0).unwrap();
    let decoded: WindowFinalised = soroban_sdk::FromVal::from_val(&env, &data);
    assert_eq!(decoded.finalised_at, u64::MAX);
}

#[test]
fn claim_submitted_emits_expected_event() {
    let (env, contract) = setup();
    let window_id = Symbol::new(&env, "win_4");
    let claimant = Address::generate(&env);
    let amount = 1_000i128;

    claim_submitted(&env, &contract, &window_id, &claimant, amount);

    let events = env.events().all();
    assert_eq!(events.len(), 1);
    let (emitter, _, data) = events.get(0).unwrap();
    assert_eq!(emitter, contract);
    let decoded: ClaimSubmitted = soroban_sdk::FromVal::from_val(&env, &data);
    assert_eq!(
        decoded,
        ClaimSubmitted {
            window_id: window_id.clone(),
            claimant: claimant.clone(),
            amount,
        }
    );
}

#[test]
fn claim_submitted_boundary_zero_amount() {
    let (env, contract) = setup();
    let window_id = Symbol::new(&env, "win_claim_zero");
    let claimant = Address::generate(&env);

    claim_submitted(&env, &contract, &window_id, &claimant, 0);

    let events = env.events().all();
    assert_eq!(events.len(), 1);
    let (_, _, data) = events.get(0).unwrap();
    let decoded: ClaimSubmitted = soroban_sdk::FromVal::from_val(&env, &data);
    assert_eq!(decoded.amount, 0);
}

#[test]
fn claim_submitted_boundary_max_amount() {
    let (env, contract) = setup();
    let window_id = Symbol::new(&env, "win_claim_max");
    let claimant = Address::generate(&env);

    claim_submitted(&env, &contract, &window_id, &claimant, i128::MAX);

    let events = env.events().all();
    assert_eq!(events.len(), 1);
    let (_, _, data) = events.get(0).unwrap();
    let decoded: ClaimSubmitted = soroban_sdk::FromVal::from_val(&env, &data);
    assert_eq!(decoded.amount, i128::MAX);
}

#[test]
fn multiple_events_are_emitted_in_order() {
    let (env, contract) = setup();
    let window_id = Symbol::new(&env, "win_seq");
    let claimant = Address::generate(&env);

    window_opened(&env, &contract, &window_id, 1, 10);
    claim_submitted(&env, &contract, &window_id, &claimant, 5);
    window_closed(&env, &contract, &window_id, 11);
    window_finalised(&env, &contract, &window_id, 12);

    let events = env.events().all();
    assert_eq!(events.len(), 4);

    let (_, _, d0) = events.get(0).unwrap();
    let _: WindowOpened = soroban_sdk::FromVal::from_val(&env, &d0);
    let (_, _, d1) = events.get(1).unwrap();
    let _: ClaimSubmitted = soroban_sdk::FromVal::from_val(&env, &d1);
    let (_, _, d2) = events.get(2).unwrap();
    let _: WindowClosed = soroban_sdk::FromVal::from_val(&env, &d2);
    let (_, _, d3) = events.get(3).unwrap();
    let _: WindowFinalised = soroban_sdk::FromVal::from_val(&env, &d3);
}
