use soroban_sdk::{contracttype, Address, Bytes, Symbol};

/// Storage keys for the event-sink contract.
///
/// `Config` and `PendingAdmin` live in instance storage.
/// `EntryCount` is an instance-storage monotonic counter.
/// There are no persistent per-entry storage keys: entries are emitted as
/// ledger events, not stored on-chain, keeping the footprint minimal.
#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum DataKey {
    /// Instance storage: main configuration record.
    Config,
    /// Instance storage: proposed next admin for two-step rotation.
    PendingAdmin,
    /// Instance storage: monotonic count of accepted entries.
    EntryCount,
    /// Instance storage: re-entrancy guard flag (issue #460).
    /// Set to `true` on entry to `emit` / `batch_emit`, cleared on exit.
    /// A second invocation that finds this flag set returns
    /// [`SinkError::ReentrancyGuard`] immediately, before reading any other
    /// state.
    Executing,
}

/// On-chain configuration record for the event-sink.
#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SinkConfig {
    /// Address authorised to call admin-gated operations.
    pub admin: Address,
    /// Whether new `emit` calls are accepted.  When `false`, all `emit` and
    /// `batch_emit` calls return [`SinkError::Unauthorized`].
    pub accepting: bool,
}

/// A single structured audit-log entry passed to `emit`.
///
/// # Fields
///
/// | Field | Constraint | Purpose |
/// |-------|-----------|---------|
/// | `source_contract` | non-zero address | identifies the calling contract |
/// | `topic` | non-empty Symbol | machine-readable event category |
/// | `sequence` | > 0 | caller-assigned monotonic counter for gap detection |
/// | `payload` | ≤ `MAX_PAYLOAD_BYTES` | arbitrary encoded data |
#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SinkEntry {
    /// The contract that is reporting this event.
    pub source_contract: Address,
    /// Short machine-readable category string (e.g. `"stream_created"`).
    pub topic: Symbol,
    /// Caller-assigned sequence number, must be > 0.
    pub sequence: u64,
    /// Arbitrary encoded payload bytes, length ≤ `MAX_PAYLOAD_BYTES`.
    pub payload: Bytes,
}

#[cfg(test)]
mod tests {
    use super::*;
    use soroban_sdk::{testutils::Address as _, Env, Symbol};

    #[test]
    fn data_key_variants_are_distinct_and_cloneable() {
        let keys = [
            DataKey::Config,
            DataKey::PendingAdmin,
            DataKey::EntryCount,
            DataKey::Executing,
        ];

        for (i, key) in keys.iter().enumerate() {
            assert_eq!(key, &key.clone());
            for (j, other) in keys.iter().enumerate() {
                if i == j {
                    assert_eq!(key, other);
                } else {
                    assert_ne!(key, other);
                }
            }
        }
    }

    #[test]
    fn sink_config_accepting_true_and_false_are_distinct() {
        let env = Env::default();
        let admin = Address::generate(&env);

        let accepting = SinkConfig {
            admin: admin.clone(),
            accepting: true,
        };
        let paused = SinkConfig {
            admin: admin.clone(),
            accepting: false,
        };

        assert_eq!(accepting, accepting.clone());
        assert_eq!(paused, paused.clone());
        assert_ne!(accepting, paused);
        assert!(accepting.accepting);
        assert!(!paused.accepting);
        assert_eq!(accepting.admin, admin);
        assert_eq!(paused.admin, admin);
    }

    #[test]
    fn sink_config_different_admins_are_distinct() {
        let env = Env::default();
        let admin_a = Address::generate(&env);
        let admin_b = Address::generate(&env);

        let config_a = SinkConfig {
            admin: admin_a,
            accepting: true,
        };
        let config_b = SinkConfig {
            admin: admin_b,
            accepting: true,
        };

        assert_ne!(config_a, config_b);
    }

    #[test]
    fn sink_entry_happy_path_fields_round_trip() {
        let env = Env::default();
        let source = Address::generate(&env);
        let topic = Symbol::new(&env, "stream_created");
        let payload = Bytes::from_slice(&env, b"hello");

        let entry = SinkEntry {
            source_contract: source.clone(),
            topic: topic.clone(),
            sequence: 1,
            payload: payload.clone(),
        };

        assert_eq!(entry.source_contract, source);
        assert_eq!(entry.topic, topic);
        assert_eq!(entry.sequence, 1);
        assert_eq!(entry.payload, payload);
        assert_eq!(entry, entry.clone());
    }

    #[test]
    fn sink_entry_empty_payload_is_allowed() {
        let env = Env::default();
        let source = Address::generate(&env);
        let topic = Symbol::new(&env, "empty");
        let payload = Bytes::new(&env);

        let entry = SinkEntry {
            source_contract: source,
            topic,
            sequence: 1,
            payload: payload.clone(),
        };

        assert_eq!(entry.payload.len(), 0);
        assert_eq!(entry.payload, payload);
    }

    #[test]
    fn sink_entry_sequence_boundaries_are_distinct() {
        let env = Env::default();
        let source = Address::generate(&env);
        let topic = Symbol::new(&env, "seq");
        let payload = Bytes::new(&env);

        let zero = SinkEntry {
            source_contract: source.clone(),
            topic: topic.clone(),
            sequence: 0,
            payload: payload.clone(),
        };
        let one = SinkEntry {
            source_contract: source.clone(),
            topic: topic.clone(),
            sequence: 1,
            payload: payload.clone(),
        };
        let max = SinkEntry {
            source_contract: source,
            topic,
            sequence: u64::MAX,
            payload,
        };

        assert_eq!(zero.sequence, 0);
        assert_eq!(one.sequence, 1);
        assert_eq!(max.sequence, u64::MAX);
        assert_ne!(zero, one);
        assert_ne!(one, max);
    }

    #[test]
    fn sink_entry_different_topics_are_distinct() {
        let env = Env::default();
        let source = Address::generate(&env);
        let payload = Bytes::new(&env);

        let entry_a = SinkEntry {
            source_contract: source.clone(),
            topic: Symbol::new(&env, "topic_a"),
            sequence: 1,
            payload: payload.clone(),
        };
        let entry_b = SinkEntry {
            source_contract: source,
            topic: Symbol::new(&env, "topic_b"),
            sequence: 1,
            payload,
        };

        assert_ne!(entry_a, entry_b);
    }

    #[test]
    fn sink_entry_different_payloads_are_distinct() {
        let env = Env::default();
        let source = Address::generate(&env);
        let topic = Symbol::new(&env, "payload");

        let entry_a = SinkEntry {
            source_contract: source.clone(),
            topic: topic.clone(),
            sequence: 1,
            payload: Bytes::from_slice(&env, b"a"),
        };
        let entry_b = SinkEntry {
            source_contract: source,
            topic,
            sequence: 1,
            payload: Bytes::from_slice(&env, b"b"),
        };

        assert_ne!(entry_a, entry_b);
    }
}
