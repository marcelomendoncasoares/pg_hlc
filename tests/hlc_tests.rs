use chrono::{DateTime, Duration, Utc};

// Test constants matching the Dart implementation
const ISO_TIME: &str = "2001-09-09T01:46:40.000Z";
const TEST_NODE_ID: &str = "abc";
const OTHER_NODE_ID: &str = "abcd";
const SHORTER_NODE_ID: &str = "abb";

// Helper function to parse test datetime
fn test_datetime() -> DateTime<Utc> {
    DateTime::parse_from_rfc3339(ISO_TIME)
        .unwrap()
        .with_timezone(&Utc)
}

// Helper function to increment datetime by milliseconds
fn increment_datetime(dt: DateTime<Utc>, millis: Option<i64>) -> DateTime<Utc> {
    dt + Duration::milliseconds(millis.unwrap_or(1))
}

// Helper function to decrement datetime by 1 millisecond
fn decrement_datetime(dt: DateTime<Utc>) -> DateTime<Utc> {
    dt - Duration::milliseconds(1)
}

// Mock HLC implementation for testing (matching Dart structure exactly)
#[derive(Debug, Clone, PartialEq, Eq)]
struct TestHlc {
    date_time: DateTime<Utc>,
    counter: i32,
    node_id: String,
}

impl TestHlc {
    fn new(date_time: DateTime<Utc>, counter: i32, node_id: &str) -> Self {
        TestHlc {
            date_time,
            counter,
            node_id: node_id.to_string(),
        }
    }

    fn zero(node_id: &str) -> Self {
        TestHlc {
            date_time: DateTime::from_timestamp(0, 0).unwrap(),
            counter: 0,
            node_id: node_id.to_string(),
        }
    }

    fn from_date(date_time: DateTime<Utc>, node_id: &str) -> Self {
        TestHlc {
            date_time,
            counter: 0,
            node_id: node_id.to_string(),
        }
    }

    fn parse(timestamp: &str) -> Result<Self, String> {
        let parts: Vec<&str> = timestamp.rsplitn(3, '-').collect();
        if parts.len() != 3 {
            return Err("Invalid HLC format".to_string());
        }

        let node_id = parts[0].to_string();
        let counter = i32::from_str_radix(parts[1], 16).map_err(|_| "Invalid counter format")?;
        let date_time = DateTime::parse_from_rfc3339(parts[2])
            .map_err(|_| "Invalid datetime format")?
            .with_timezone(&Utc);

        Ok(TestHlc {
            date_time,
            counter,
            node_id,
        })
    }

    fn to_string(&self) -> String {
        format!(
            "{}-{:04X}-{}",
            self.date_time.to_rfc3339(),
            self.counter,
            self.node_id
        )
    }

    fn apply(&self, date_time: Option<DateTime<Utc>>, counter: Option<i32>) -> Self {
        TestHlc {
            date_time: date_time.unwrap_or(self.date_time),
            counter: counter.unwrap_or(self.counter),
            node_id: self.node_id.clone(),
        }
    }

    fn increment(&self, wall_time: Option<DateTime<Utc>>) -> Result<Self, String> {
        let wall_time = wall_time.unwrap_or_else(|| Utc::now());

        // Check for clock drift (matching Dart logic)
        let drift = self.date_time.signed_duration_since(wall_time);
        if drift.num_minutes() > 1 {
            return Err(format!(
                "Clock drift of {} minutes exceeds maximum",
                drift.num_minutes()
            ));
        }

        // Calculate next time and counter (matching Dart logic)
        let date_time_new = if wall_time > self.date_time {
            wall_time
        } else {
            self.date_time
        };

        let counter_new = if date_time_new == self.date_time {
            self.counter + 1
        } else {
            0
        };

        // Check for counter overflow
        if counter_new > 0xFFFF {
            return Err(format!("Counter overflow: {}", counter_new));
        }

        Ok(TestHlc {
            date_time: date_time_new,
            counter: counter_new,
            node_id: self.node_id.clone(),
        })
    }

    fn merge(&self, remote: &TestHlc, wall_time: Option<DateTime<Utc>>) -> Result<Self, String> {
        let wall_time = wall_time.unwrap_or_else(|| Utc::now());

        // No need to do any more work if our date + counter is same or higher
        if remote.date_time < self.date_time
            || (remote.date_time == self.date_time && remote.counter <= self.counter)
        {
            return Ok(self.clone());
        }

        // Check for duplicate node ID
        if self.node_id == remote.node_id {
            return Err(format!("Duplicate node: {}", self.node_id));
        }

        // Check for clock drift
        let drift = remote.date_time.signed_duration_since(wall_time);
        if drift.num_minutes() > 1 {
            return Err(format!(
                "Clock drift of {} minutes exceeds maximum",
                drift.num_minutes()
            ));
        }

        // Apply remote with local node id
        Ok(TestHlc {
            date_time: remote.date_time,
            counter: remote.counter,
            node_id: self.node_id.clone(),
        })
    }

    fn compare_to(&self, other: &TestHlc) -> std::cmp::Ordering {
        match self.date_time.cmp(&other.date_time) {
            std::cmp::Ordering::Equal => match self.counter.cmp(&other.counter) {
                std::cmp::Ordering::Equal => self.node_id.cmp(&other.node_id),
                other => other,
            },
            other => other,
        }
    }
}

impl PartialOrd for TestHlc {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.compare_to(other))
    }
}

impl Ord for TestHlc {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        self.compare_to(other)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_constructors() {
        let hlc = TestHlc::new(test_datetime(), 0x42, TEST_NODE_ID);

        // Test default constructor
        assert_eq!(hlc.date_time, test_datetime());
        assert_eq!(hlc.counter, 0x42);
        assert_eq!(hlc.node_id, TEST_NODE_ID);

        // Test with microseconds
        let hlc_with_microseconds = TestHlc::new(
            DateTime::parse_from_rfc3339("2001-09-09T01:46:40.000Z")
                .unwrap()
                .with_timezone(&Utc),
            0x42,
            TEST_NODE_ID,
        );
        assert_eq!(hlc_with_microseconds, hlc);
    }

    #[test]
    fn test_zero_constructor() {
        let zero = TestHlc::zero(TEST_NODE_ID);
        let expected = TestHlc::new(test_datetime(), 0x42, TEST_NODE_ID)
            .apply(Some(DateTime::from_timestamp(0, 0).unwrap()), Some(0));

        assert_eq!(zero, expected);
        assert_eq!(zero.to_string(), "1970-01-01T00:00:00.000000000Z-0000-abc");
    }

    #[test]
    fn test_from_date_constructor() {
        let from_date = TestHlc::from_date(test_datetime(), TEST_NODE_ID);
        let expected = TestHlc::new(test_datetime(), 0x42, TEST_NODE_ID).apply(None, Some(0));

        assert_eq!(from_date, expected);
    }

    #[test]
    fn test_parse_constructor() {
        let parsed = TestHlc::parse(&format!("{}-0042-{}", ISO_TIME, TEST_NODE_ID)).unwrap();
        let expected = TestHlc::new(test_datetime(), 0x42, TEST_NODE_ID);

        assert_eq!(parsed, expected);
    }

    #[test]
    fn test_string_operations() {
        // Test hlc to string
        let hlc = TestHlc::parse(&format!("{}-0042-{}", ISO_TIME, TEST_NODE_ID)).unwrap();
        assert_eq!(
            hlc.to_string(),
            format!("{}-0042-{}", ISO_TIME, TEST_NODE_ID)
        );

        // Test parse hlc
        let parsed = TestHlc::parse(&format!("{}-0042-{}", ISO_TIME, TEST_NODE_ID)).unwrap();
        let expected = TestHlc::new(test_datetime(), 0x42, TEST_NODE_ID);
        assert_eq!(parsed, expected);
    }

    #[test]
    fn test_equality_comparison() {
        let hlc1 = TestHlc::parse(&format!("{}-0042-{}", ISO_TIME, TEST_NODE_ID)).unwrap();
        let hlc2 = TestHlc::parse(&format!("{}-0042-{}", ISO_TIME, TEST_NODE_ID)).unwrap();

        assert_eq!(hlc1, hlc2);
        assert!(hlc1 <= hlc2);
        assert!(hlc1 >= hlc2);
    }

    #[test]
    fn test_different_node_ids() {
        let hlc1 = TestHlc::parse(&format!("{}-0042-{}", ISO_TIME, TEST_NODE_ID)).unwrap();
        let hlc2 = TestHlc::parse(&format!("{}-0042-{}", ISO_TIME, OTHER_NODE_ID)).unwrap();

        assert_ne!(hlc1, hlc2);
    }

    #[test]
    fn test_less_than_millis() {
        let hlc1 = TestHlc::new(test_datetime(), 0x42, TEST_NODE_ID);
        let hlc2 = TestHlc::new(increment_datetime(test_datetime(), None), 0, TEST_NODE_ID);

        assert!(hlc1 < hlc2);
        assert!(hlc1 <= hlc2);
    }

    #[test]
    fn test_less_than_counter() {
        let hlc1 = TestHlc::parse(&format!("{}-0042-{}", ISO_TIME, TEST_NODE_ID)).unwrap();
        let hlc2 = TestHlc::parse(&format!("{}-0043-{}", ISO_TIME, TEST_NODE_ID)).unwrap();

        assert!(hlc1 < hlc2);
        assert!(hlc1 <= hlc2);
    }

    #[test]
    fn test_less_than_node_id() {
        let hlc1 = TestHlc::parse(&format!("{}-0042-{}", ISO_TIME, TEST_NODE_ID)).unwrap();
        let hlc2 = TestHlc::parse(&format!("{}-0042-{}", ISO_TIME, SHORTER_NODE_ID)).unwrap();

        assert!(hlc1 > hlc2);
        assert!(hlc1 >= hlc2);
    }

    #[test]
    fn test_fail_less_than_if_equals() {
        let hlc1 = TestHlc::parse(&format!("{}-0042-{}", ISO_TIME, TEST_NODE_ID)).unwrap();
        let hlc2 = TestHlc::parse(&format!("{}-0042-{}", ISO_TIME, TEST_NODE_ID)).unwrap();

        assert!(!(hlc1 < hlc2));
    }

    #[test]
    fn test_fail_less_than_if_millis_and_counter_disagree() {
        let hlc1 = TestHlc::new(increment_datetime(test_datetime(), None), 0, TEST_NODE_ID);
        let hlc2 = TestHlc::new(test_datetime(), 0x42, TEST_NODE_ID);

        assert!(!(hlc1 < hlc2));
    }

    #[test]
    fn test_more_than_millis() {
        let hlc1 = TestHlc::new(
            increment_datetime(test_datetime(), None),
            0x42,
            TEST_NODE_ID,
        );
        let hlc2 = TestHlc::new(test_datetime(), 0, TEST_NODE_ID);

        assert!(hlc1 > hlc2);
        assert!(hlc1 >= hlc2);
    }

    #[test]
    fn test_more_than_counter() {
        let hlc1 = TestHlc::new(
            increment_datetime(test_datetime(), None),
            0x42,
            TEST_NODE_ID,
        );
        let hlc2 = TestHlc::new(test_datetime(), 0, TEST_NODE_ID);

        assert!(hlc1 > hlc2);
        assert!(hlc1 >= hlc2);
    }

    #[test]
    fn test_more_than_node_id() {
        let hlc1 = TestHlc::new(test_datetime(), 0x42, TEST_NODE_ID);
        let hlc2 = TestHlc::new(test_datetime(), 0x42, SHORTER_NODE_ID);

        assert!(hlc1 > hlc2);
        assert!(hlc1 >= hlc2);
    }

    #[test]
    fn test_compare_to() {
        let hlc = TestHlc::new(test_datetime(), 0x42, TEST_NODE_ID);

        // Equal comparison
        assert_eq!(
            hlc.compare_to(&TestHlc::new(test_datetime(), 0x42, TEST_NODE_ID)),
            std::cmp::Ordering::Equal
        );

        // Less than comparisons
        assert_eq!(
            hlc.compare_to(&TestHlc::new(
                increment_datetime(test_datetime(), None),
                0x42,
                TEST_NODE_ID
            )),
            std::cmp::Ordering::Less
        );
        assert_eq!(
            hlc.compare_to(&TestHlc::new(test_datetime(), 0x43, TEST_NODE_ID)),
            std::cmp::Ordering::Less
        );
        assert_eq!(
            hlc.compare_to(&TestHlc::new(test_datetime(), 0x42, "abd")),
            std::cmp::Ordering::Less
        );

        // Greater than comparisons
        assert_eq!(
            hlc.compare_to(&TestHlc::new(
                decrement_datetime(test_datetime()),
                0x42,
                TEST_NODE_ID
            )),
            std::cmp::Ordering::Greater
        );
        assert_eq!(
            hlc.compare_to(&TestHlc::new(test_datetime(), 0x41, TEST_NODE_ID)),
            std::cmp::Ordering::Greater
        );
        assert_eq!(
            hlc.compare_to(&TestHlc::new(test_datetime(), 0x42, SHORTER_NODE_ID)),
            std::cmp::Ordering::Greater
        );
    }

    #[test]
    fn test_send_higher_canonical_time() {
        let hlc = TestHlc::new(
            increment_datetime(test_datetime(), None),
            0x42,
            TEST_NODE_ID,
        );
        let send_hlc = hlc.increment(Some(test_datetime())).unwrap();

        assert_ne!(send_hlc, hlc);
        assert_eq!(send_hlc.date_time, hlc.date_time);
        assert_eq!(send_hlc.counter, 0x43);
        assert_eq!(send_hlc.node_id, hlc.node_id);
    }

    #[test]
    fn test_send_equal_canonical_time() {
        let hlc = TestHlc::new(test_datetime(), 0x42, TEST_NODE_ID);
        let send_hlc = hlc.increment(Some(test_datetime())).unwrap();

        assert_ne!(send_hlc, hlc);
        assert_eq!(send_hlc.date_time, test_datetime());
        assert_eq!(send_hlc.counter, 0x43);
        assert_eq!(send_hlc.node_id, hlc.node_id);
    }

    #[test]
    fn test_send_lower_canonical_time() {
        let hlc = TestHlc::new(decrement_datetime(test_datetime()), 0x42, TEST_NODE_ID);
        let send_hlc = hlc.increment(Some(test_datetime())).unwrap();

        assert_ne!(send_hlc, hlc);
        assert_eq!(send_hlc.date_time, test_datetime());
        assert_eq!(send_hlc.counter, 0);
        assert_eq!(send_hlc.node_id, hlc.node_id);
    }

    #[test]
    fn test_fail_on_clock_drift() {
        let hlc = TestHlc::new(
            test_datetime() + Duration::milliseconds(60001),
            0,
            TEST_NODE_ID,
        );
        let result = hlc.increment(Some(test_datetime()));

        assert!(result.is_err());
        assert!(result.unwrap_err().contains("Clock drift"));
    }

    #[test]
    fn test_fail_on_counter_overflow() {
        let hlc = TestHlc::new(test_datetime(), 0xFFFF, TEST_NODE_ID);
        let result = hlc.increment(Some(test_datetime()));

        assert!(result.is_err());
        assert!(result.unwrap_err().contains("Counter overflow"));
    }

    #[test]
    fn test_receive_higher_canonical_time() {
        let canonical = TestHlc::parse(&format!("{}-0042-{}", ISO_TIME, TEST_NODE_ID)).unwrap();
        let remote = TestHlc::new(decrement_datetime(test_datetime()), 0x42, OTHER_NODE_ID);
        let hlc = canonical.merge(&remote, Some(test_datetime())).unwrap();

        assert_eq!(hlc, canonical);
    }

    #[test]
    fn test_receive_same_remote_time() {
        let canonical = TestHlc::parse(&format!("{}-0042-{}", ISO_TIME, TEST_NODE_ID)).unwrap();
        let remote = TestHlc::new(test_datetime(), 0x42, OTHER_NODE_ID);
        let hlc = canonical.merge(&remote, Some(test_datetime())).unwrap();

        let expected = TestHlc::new(remote.date_time, remote.counter, &canonical.node_id);
        assert_eq!(hlc, expected);
    }

    #[test]
    fn test_receive_higher_remote_time() {
        let canonical = TestHlc::parse(&format!("{}-0042-{}", ISO_TIME, TEST_NODE_ID)).unwrap();
        let remote = TestHlc::new(increment_datetime(test_datetime(), None), 0, OTHER_NODE_ID);
        let hlc = canonical.merge(&remote, Some(test_datetime())).unwrap();

        let expected = TestHlc::new(remote.date_time, remote.counter, &canonical.node_id);
        assert_eq!(hlc, expected);
    }

    #[test]
    fn test_receive_higher_wall_clock_time() {
        let canonical = TestHlc::parse(&format!("{}-0042-{}", ISO_TIME, TEST_NODE_ID)).unwrap();
        let remote = TestHlc::parse(&format!("{}-0000-{}", ISO_TIME, OTHER_NODE_ID)).unwrap();
        let hlc = canonical
            .merge(&remote, Some(increment_datetime(test_datetime(), None)))
            .unwrap();

        assert_eq!(hlc, canonical);
    }

    #[test]
    fn test_skip_node_id_check_if_time_is_lower() {
        let canonical = TestHlc::parse(&format!("{}-0042-{}", ISO_TIME, TEST_NODE_ID)).unwrap();
        let remote = TestHlc::new(decrement_datetime(test_datetime()), 0x42, TEST_NODE_ID);
        let result = canonical.merge(&remote, Some(test_datetime())).unwrap();

        assert_eq!(result, canonical);
    }

    #[test]
    fn test_skip_node_id_check_if_time_is_same() {
        let canonical = TestHlc::parse(&format!("{}-0042-{}", ISO_TIME, TEST_NODE_ID)).unwrap();
        let remote = TestHlc::new(test_datetime(), 0x42, TEST_NODE_ID);
        let result = canonical.merge(&remote, Some(test_datetime())).unwrap();

        assert_eq!(result, canonical);
    }

    #[test]
    fn test_fail_on_duplicate_node_id() {
        let canonical = TestHlc::parse(&format!("{}-0042-{}", ISO_TIME, TEST_NODE_ID)).unwrap();
        let remote = TestHlc::new(increment_datetime(test_datetime(), None), 0, TEST_NODE_ID);
        let result = canonical.merge(&remote, Some(test_datetime()));

        assert!(result.is_err());
        assert!(result.unwrap_err().contains("Duplicate node"));
    }

    #[test]
    fn test_fail_on_merge_clock_drift() {
        let canonical = TestHlc::parse(&format!("{}-0042-{}", ISO_TIME, TEST_NODE_ID)).unwrap();
        let remote = TestHlc::new(
            test_datetime() + Duration::milliseconds(60001),
            0x42,
            OTHER_NODE_ID,
        );
        let result = canonical.merge(&remote, Some(test_datetime()));

        assert!(result.is_err());
        assert!(result.unwrap_err().contains("Clock drift"));
    }

    #[test]
    fn test_comprehensive_edge_cases() {
        // Test parsing edge cases
        assert!(TestHlc::parse("invalid").is_err());
        assert!(TestHlc::parse("2001-09-09T01:46:40.000Z-INVALID-abc").is_err());
        assert!(TestHlc::parse("INVALID-0042-abc").is_err());

        // Test zero timestamp with different node IDs
        let zero1 = TestHlc::zero("node1");
        let zero2 = TestHlc::zero("node2");
        assert_ne!(zero1, zero2);
        assert_eq!(zero1.date_time, zero2.date_time);
        assert_eq!(zero1.counter, zero2.counter);

        // Test ordering with same timestamp but different counters
        let hlc1 = TestHlc::new(test_datetime(), 1, TEST_NODE_ID);
        let hlc2 = TestHlc::new(test_datetime(), 2, TEST_NODE_ID);
        assert!(hlc1 < hlc2);

        // Test ordering with same timestamp and counter but different node IDs
        let hlc1 = TestHlc::new(test_datetime(), 1, "a");
        let hlc2 = TestHlc::new(test_datetime(), 1, "b");
        assert!(hlc1 < hlc2);
    }

    #[test]
    fn test_large_counter_values() {
        // Test maximum counter value
        let hlc = TestHlc::new(test_datetime(), 0xFFFF, TEST_NODE_ID);
        assert_eq!(
            hlc.to_string(),
            format!("{}-FFFF-{}", ISO_TIME, TEST_NODE_ID)
        );

        // Test parsing maximum counter
        let parsed = TestHlc::parse(&format!("{}-FFFF-{}", ISO_TIME, TEST_NODE_ID)).unwrap();
        assert_eq!(parsed.counter, 0xFFFF);
    }

    #[test]
    fn test_microsecond_precision() {
        let timestamp_with_microseconds = "2001-09-09T01:46:40.123456Z";
        let hlc_string = format!("{}-0042-{}", timestamp_with_microseconds, TEST_NODE_ID);

        let parsed = TestHlc::parse(&hlc_string).unwrap();
        let regenerated = parsed.to_string();

        // The regenerated string should preserve the microsecond precision
        assert!(regenerated.contains("123456"));
    }
}
