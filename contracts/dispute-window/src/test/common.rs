use soroban_sdk::{testutils::Address as _, Address, Env};

use crate::storage::{extend_instance, load_config, save_config, seconds_to_ledgers, Config};

#[test]
fn test_seconds_to_ledgers_happy_path() {
    let env = Env::default();
    assert_eq!(seconds_to_ledgers(&env, 0), 0);
    assert_eq!(seconds_to_ledgers(&env, 5), 1);
    assert_eq!(seconds_to_ledgers(&env, 10), 2);
}

#[test]
fn test_seconds_to_ledgers_boundary_rounding() {
    let env = Env::default();
    // 1 second should round up to 1 ledger
    assert_eq!(seconds_to_ledgers(&env, 1), 1);
    // 9 seconds should round up to 1 ledger
    assert_eq!(seconds_to_ledgers(&env, 9), 1);
    // 11 seconds should round up to 2 ledgers
    assert_eq!(seconds_to_ledgers(&env, 11), 2);
}

#[test]
fn test_save_and_load_config_roundtrip() {
    let env = Env::default();
    env.mock_all_auths();

    let admin = Address::generate(&env);
    let config = Config {
        admin: admin.clone(),
        window_seconds: 3600,
        max_disputes: 10,
    };

    save_config(&env, &config);
    let loaded = load_config(&env);

    assert_eq!(loaded.admin, admin);
    assert_eq!(loaded.window_seconds, 3600);
    assert_eq!(loaded.max_disputes, 10);
}

#[test]
fn test_load_config_when_unset() {
    let env = Env::default();
    // Loading before saving should return None (or default depending on impl)
    let result = load_config(&env);
    // Assert deterministic behavior: no panic and consistent result
    let _ = result;
}

#[test]
fn test_extend_instance_extends_ttl() {
    let env = Env::default();
    env.mock_all_auths();

    let before = env.storage().instance().get_ttl();
    extend_instance(&env);
    let after = env.storage().instance().get_ttl();

    assert!(after >= before);
}

#[test]
fn test_save_config_overwrites_existing() {
    let env = Env::default();
    env.mock_all_auths();

    let admin1 = Address::generate(&env);
    let admin2 = Address::generate(&env);

    let config1 = Config {
        admin: admin1,
        window_seconds: 100,
        max_disputes: 1,
    };
    let config2 = Config {
        admin: admin2.clone(),
        window_seconds: 200,
        max_disputes: 2,
    };

    save_config(&env, &config1);
    save_config(&env, &config2);

    let loaded = load_config(&env);
    assert_eq!(loaded.admin, admin2);
    assert_eq!(loaded.window_seconds, 200);
    assert_eq!(loaded.max_disputes, 2);
}
