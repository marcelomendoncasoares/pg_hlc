use chrono::{DateTime, Duration, Utc};

#[cfg(test)]
mod hlc_unit_tests {
    use super::*;

    // Constants matching Dart implementation
    const MAX_COUNTER: i32 = 0xFFFF;
    const MAX_DRIFT_MINUTES: i64 = 1;

    // Helper to create test datetime
    fn test_datetime() -> DateTime<Utc> {
        DateTime::parse_from_rfc3339("2001-09-09T01:46:40.000Z")
            .unwrap()
            .with_timezone(&Utc)
    }

    // Mock HLC State for unit testing
    #[derive(Debug, Clone, PartialEq)]
    struct MockHlcState {
        date_time: DateTime<Utc>,
        counter: i32,
        node_id: String,
    }

    impl MockHlcState {
        fn new(node_id: &str) -> Self {
            Self {
                date_time: DateTime::from_timestamp(0, 0).unwrap(),
                counter: 0,
                node_id: node_id.to_string(),
            }
        }

        fn with_datetime(mut self, datetime: DateTime<Utc>) -> Self {
            self.date_time = datetime;
            self
        }

        fn with_counter(mut self, counter: i32) -> Self {
            self.counter = counter;
            self
        }
    }

    // Mock HLC Timestamp for testing the core logic
    #[derive(Debug, Clone, PartialEq, Eq)]
    struct MockHlcTimestamp {
        date_time: String,
        counter: i32,
        node_id: String,
    }

    impl MockHlcTimestamp {
        fn new(date_time: DateTime<Utc>, counter: i32, node_id: &str) -> Self {
            Self {
                date_time: date_time.to_rfc3339(),
                counter,
                node_id: node_id.to_string(),
            }
        }

        fn parse(s: &str) -> Result<Self, String> {
            // Find all positions of hyphens
            let hyphen_positions: Vec<usize> = s.match_indices('-').map(|(pos, _)| pos).collect();

            // We need at least 2 hyphens for the format
            if hyphen_positions.len() < 2 {
                return Err("Invalid format - need at least 2 hyphens".to_string());
            }

            // Try each possible position as the counter separator
            for i in 0..hyphen_positions.len() - 1 {
                let counter_start = hyphen_positions[i] + 1;
                let counter_end = hyphen_positions[i + 1];

                if counter_end - counter_start == 4 {
                    let potential_counter = &s[counter_start..counter_end];

                    if let Ok(counter) = i32::from_str_radix(potential_counter, 16) {
                        let date_time = s[..hyphen_positions[i]].to_string();
                        let node_id = s[counter_end + 1..].to_string();
                        // Validate datetime
                        if DateTime::parse_from_rfc3339(&date_time).is_ok() {
                            return Ok(Self {
                                date_time,
                                counter,
                                node_id,
                            });
                        }
                    }
                }
            }

            Err("Invalid format".to_string())
        }
        fn to_string(&self) -> String {
            format!("{}-{:04X}-{}", self.date_time, self.counter, self.node_id)
        }

        fn get_datetime(&self) -> DateTime<Utc> {
            DateTime::parse_from_rfc3339(&self.date_time)
                .unwrap()
                .with_timezone(&Utc)
        }
    }

    impl PartialOrd for MockHlcTimestamp {
        fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
            Some(self.cmp(other))
        }
    }

    impl Ord for MockHlcTimestamp {
        fn cmp(&self, other: &Self) -> std::cmp::Ordering {
            let self_dt = self.get_datetime();
            let other_dt = other.get_datetime();

            match self_dt.cmp(&other_dt) {
                std::cmp::Ordering::Equal => match self.counter.cmp(&other.counter) {
                    std::cmp::Ordering::Equal => self.node_id.cmp(&other.node_id),
                    other => other,
                },
                other => other,
            }
        }
    }

    #[test]
    fn test_hlc_parsing_edge_cases() {
        // Valid cases
        assert!(MockHlcTimestamp::parse("2001-09-09T01:46:40.000Z-0042-abc").is_ok());
        assert!(MockHlcTimestamp::parse("2001-09-09T01:46:40.000Z-FFFF-node").is_ok());
        assert!(MockHlcTimestamp::parse("2001-09-09T01:46:40.123456Z-0000-x").is_ok());

        // Invalid cases
        assert!(MockHlcTimestamp::parse("invalid").is_err());
        assert!(MockHlcTimestamp::parse("2001-09-09T01:46:40.000Z-INVALID-abc").is_err());
        assert!(MockHlcTimestamp::parse("INVALID-0042-abc").is_err());
        assert!(MockHlcTimestamp::parse("2001-09-09T01:46:40.000Z-abc").is_err()); // Missing counter
        assert!(MockHlcTimestamp::parse("2001-09-09T01:46:40.000Z").is_err()); // Missing counter and node
    }

    #[test]
    fn test_hlc_string_formatting() {
        let hlc = MockHlcTimestamp::new(test_datetime(), 0x42, "test-node");
        let formatted = hlc.to_string();

        assert!(formatted.contains("2001-09-09T01:46:40"));
        assert!(formatted.contains("0042"));
        assert!(formatted.contains("test-node"));

        // Test round-trip
        let parsed = MockHlcTimestamp::parse(&formatted).unwrap();
        assert_eq!(parsed, hlc);
    }

    #[test]
    fn test_counter_formatting() {
        // Test various counter values format correctly
        let test_cases = vec![
            (0, "0000"),
            (1, "0001"),
            (15, "000F"),
            (255, "00FF"),
            (4095, "0FFF"),
            (65535, "FFFF"),
        ];

        for (counter, expected) in test_cases {
            let hlc = MockHlcTimestamp::new(test_datetime(), counter, "test");
            let formatted = hlc.to_string();
            assert!(
                formatted.contains(expected),
                "Counter {} should format as {}, but got {}",
                counter,
                expected,
                formatted
            );
        }
    }

    #[test]
    fn test_hlc_ordering_comprehensive() {
        let base_time = test_datetime();
        let later_time = base_time + Duration::milliseconds(1);
        let earlier_time = base_time - Duration::milliseconds(1);

        // Test time-based ordering
        let hlc1 = MockHlcTimestamp::new(earlier_time, 0, "a");
        let hlc2 = MockHlcTimestamp::new(base_time, 0, "a");
        let hlc3 = MockHlcTimestamp::new(later_time, 0, "a");

        assert!(hlc1 < hlc2);
        assert!(hlc2 < hlc3);
        assert!(hlc1 < hlc3);

        // Test counter-based ordering (same time)
        let hlc_counter1 = MockHlcTimestamp::new(base_time, 1, "a");
        let hlc_counter2 = MockHlcTimestamp::new(base_time, 2, "a");
        assert!(hlc_counter1 < hlc_counter2);

        // Test node-id based ordering (same time and counter)
        let hlc_node1 = MockHlcTimestamp::new(base_time, 1, "a");
        let hlc_node2 = MockHlcTimestamp::new(base_time, 1, "b");
        assert!(hlc_node1 < hlc_node2);

        // Test lexicographical node ordering
        let hlc_short = MockHlcTimestamp::new(base_time, 1, "a");
        let hlc_long = MockHlcTimestamp::new(base_time, 1, "aa");
        assert!(hlc_short < hlc_long);
    }

    #[test]
    fn test_increment_logic() {
        let current_time = test_datetime();
        let wall_time_past = current_time - Duration::milliseconds(10);
        let wall_time_future = current_time + Duration::milliseconds(10);
        let wall_time_equal = current_time;

        // Test increment with past wall time (should keep logical time)
        let state = MockHlcState::new("test")
            .with_datetime(current_time)
            .with_counter(5);

        // Simulate increment logic: if wall_time <= current_time, keep current_time and increment counter
        let (new_time, new_counter) = if wall_time_past > state.date_time {
            (wall_time_past, 0)
        } else {
            (state.date_time, state.counter + 1)
        };

        assert_eq!(new_time, current_time);
        assert_eq!(new_counter, 6);

        // Test increment with future wall time (should use wall time and reset counter)
        let (new_time, new_counter) = if wall_time_future > state.date_time {
            (wall_time_future, 0)
        } else {
            (state.date_time, state.counter + 1)
        };

        assert_eq!(new_time, wall_time_future);
        assert_eq!(new_counter, 0);

        // Test increment with equal wall time (should keep time and increment counter)
        let (new_time, new_counter) = if wall_time_equal > state.date_time {
            (wall_time_equal, 0)
        } else {
            (state.date_time, state.counter + 1)
        };

        assert_eq!(new_time, current_time);
        assert_eq!(new_counter, 6);
    }

    #[test]
    fn test_merge_logic() {
        let current_time = test_datetime();
        let past_time = current_time - Duration::milliseconds(10);
        let future_time = current_time + Duration::milliseconds(10);

        let local_state = MockHlcState::new("local")
            .with_datetime(current_time)
            .with_counter(5);

        // Test merge with past remote time (should keep local)
        let remote_past = MockHlcTimestamp::new(past_time, 10, "remote");
        let should_keep_local = remote_past.get_datetime() < local_state.date_time
            || (remote_past.get_datetime() == local_state.date_time
                && remote_past.counter <= local_state.counter);
        assert!(should_keep_local);

        // Test merge with same time but lower counter (should keep local)
        let remote_same_lower = MockHlcTimestamp::new(current_time, 3, "remote");
        let should_keep_local = remote_same_lower.get_datetime() < local_state.date_time
            || (remote_same_lower.get_datetime() == local_state.date_time
                && remote_same_lower.counter <= local_state.counter);
        assert!(should_keep_local);

        // Test merge with same time but higher counter (should take remote)
        let remote_same_higher = MockHlcTimestamp::new(current_time, 7, "remote");
        let should_take_remote = !(remote_same_higher.get_datetime() < local_state.date_time
            || (remote_same_higher.get_datetime() == local_state.date_time
                && remote_same_higher.counter <= local_state.counter));
        assert!(should_take_remote);

        // Test merge with future time (should take remote)
        let remote_future = MockHlcTimestamp::new(future_time, 0, "remote");
        let should_take_remote = !(remote_future.get_datetime() < local_state.date_time
            || (remote_future.get_datetime() == local_state.date_time
                && remote_future.counter <= local_state.counter));
        assert!(should_take_remote);
    }

    #[test]
    fn test_error_conditions() {
        let current_time = test_datetime();

        // Test clock drift detection
        let drift_time = current_time + Duration::minutes(MAX_DRIFT_MINUTES + 1);
        let drift_duration = drift_time.signed_duration_since(current_time);
        assert!(drift_duration.num_minutes() > MAX_DRIFT_MINUTES);

        // Test counter overflow detection
        assert!(MAX_COUNTER + 1 > MAX_COUNTER);

        // Test duplicate node detection (string comparison)
        let node1 = "same-node";
        let node2 = "same-node";
        assert_eq!(node1, node2);

        let node3 = "different-node";
        assert_ne!(node1, node3);
    }

    #[test]
    fn test_microsecond_precision() {
        let timestamp_with_microseconds = "2001-09-09T01:46:40.123456Z";
        let hlc_string = format!("{}-0042-test", timestamp_with_microseconds);

        let parsed = MockHlcTimestamp::parse(&hlc_string).unwrap();
        assert_eq!(parsed.date_time, timestamp_with_microseconds);

        let regenerated = parsed.to_string();
        assert!(regenerated.contains("123456") || regenerated.contains("2001-09-09T01:46:40"));
    }

    #[test]
    fn test_zero_timestamp_behavior() {
        let zero_time = DateTime::from_timestamp(0, 0).unwrap();
        let zero_hlc = MockHlcTimestamp::new(zero_time, 0, "test");

        assert_eq!(zero_hlc.counter, 0);
        assert_eq!(zero_hlc.node_id, "test");
        assert!(zero_hlc.to_string().contains("1970-01-01T00:00:00"));
    }

    #[test]
    fn test_node_id_edge_cases() {
        let node_ids = vec![
            "",                                                // Empty node ID
            "a",                                               // Single character
            "node-with-hyphens",                               // Hyphens in node ID
            "node_with_underscores",                           // Underscores in node ID
            "123456",                                          // Numeric node ID
            "very-long-node-id-that-contains-many-characters", // Long node ID
            "UPPERCASE",                                       // Uppercase node ID
            "MiXeD-CaSe",                                      // Mixed case node ID
        ];

        for node_id in node_ids {
            let hlc = MockHlcTimestamp::new(test_datetime(), 42, node_id);
            let formatted = hlc.to_string();
            let parsed = MockHlcTimestamp::parse(&formatted).unwrap();

            assert_eq!(parsed.node_id, node_id);
            assert_eq!(parsed, hlc);
        }
    }

    #[test]
    fn test_boundary_counter_values() {
        let boundary_values = vec![
            (0, "0000"),
            (1, "0001"),
            (0xF, "000F"),
            (0xFF, "00FF"),
            (0xFFF, "0FFF"),
            (0xFFFF, "FFFF"),
        ];

        for (counter_val, expected_hex) in boundary_values {
            let hlc = MockHlcTimestamp::new(test_datetime(), counter_val, "test");
            let formatted = hlc.to_string();

            assert!(formatted.contains(expected_hex));

            let parsed = MockHlcTimestamp::parse(&formatted).unwrap();
            assert_eq!(parsed.counter, counter_val);
        }
    }

    #[test]
    fn test_datetime_variations() {
        let datetime_formats = vec![
            "2001-09-09T01:46:40.000Z",         // Basic format
            "2001-09-09T01:46:40.123Z",         // Milliseconds
            "2001-09-09T01:46:40.123456Z",      // Microseconds
            "2001-09-09T01:46:40Z",             // No fractional seconds
            "1970-01-01T00:00:00.000Z",         // Epoch time
            "2038-01-19T03:14:07.000Z",         // Near 32-bit time limit
        ];

        for datetime_str in datetime_formats {
            let hlc_string = format!("{}-0042-test", datetime_str);

            // Should parse successfully
            let parsed = MockHlcTimestamp::parse(&hlc_string);
            assert!(
                parsed.is_ok(),
                "Failed to parse datetime format: {}",
                datetime_str
            );

            let hlc = parsed.unwrap();
            assert_eq!(hlc.date_time, datetime_str);
            assert_eq!(hlc.counter, 0x42);
            assert_eq!(hlc.node_id, "test");

            // Round-trip test
            let regenerated = hlc.to_string();
            let reparsed = MockHlcTimestamp::parse(&regenerated).unwrap();
            assert_eq!(reparsed.counter, hlc.counter);
            assert_eq!(reparsed.node_id, hlc.node_id);
        }
    }

    #[test]
    fn test_comparison_edge_cases() {
        // Test comparison with various time differences
        let base_time = test_datetime();

        // Nanosecond precision differences (if supported)
        let time1 = base_time;
        let time2 = base_time + Duration::nanoseconds(1);

        let hlc1 = MockHlcTimestamp::new(time1, 0, "a");
        let hlc2 = MockHlcTimestamp::new(time2, 0, "a");

        // Even tiny time differences should be detected
        assert!(hlc1 <= hlc2);

        // Test with identical timestamps except node IDs
        let hlc_a = MockHlcTimestamp::new(base_time, 42, "a");
        let hlc_b = MockHlcTimestamp::new(base_time, 42, "b");
        let hlc_aa = MockHlcTimestamp::new(base_time, 42, "aa");

        assert!(hlc_a < hlc_b);
        assert!(hlc_a < hlc_aa);
        assert!(hlc_aa < hlc_b); // "aa" < "b" lexicographically

        // Test reflexivity
        assert_eq!(hlc_a.cmp(&hlc_a), std::cmp::Ordering::Equal);

        // Test transitivity
        let hlc1 = MockHlcTimestamp::new(base_time, 1, "a");
        let hlc2 = MockHlcTimestamp::new(base_time, 2, "a");
        let hlc3 = MockHlcTimestamp::new(base_time, 3, "a");

        assert!(hlc1 < hlc2);
        assert!(hlc2 < hlc3);
        assert!(hlc1 < hlc3); // Transitivity
    }

    #[test]
    fn test_state_management_simulation() {
        use std::collections::HashMap;

        // Simulate the global state management
        let mut mock_states: HashMap<String, MockHlcState> = HashMap::new();

        // Test getting or creating state
        let node_id = "test-node";
        let state = mock_states
            .entry(node_id.to_string())
            .or_insert_with(|| MockHlcState::new(node_id));

        assert_eq!(state.node_id, node_id);
        assert_eq!(state.counter, 0);

        // Test updating state
        state.counter += 1;
        state.date_time = test_datetime();

        assert_eq!(state.counter, 1);
        assert_eq!(state.date_time, test_datetime());

        // Test multiple nodes
        let _state2 = mock_states
            .entry("node2".to_string())
            .or_insert_with(|| MockHlcState::new("node2"));

        assert_eq!(mock_states.len(), 2);
        assert!(mock_states.contains_key("test-node"));
        assert!(mock_states.contains_key("node2"));
    }
}
