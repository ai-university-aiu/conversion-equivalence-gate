// Import the budget reader - Purpose: A real budget
use conversion_equivalence_gate::budget::budget_parse;
// Import the comparison - Purpose: The core under test
use conversion_equivalence_gate::comparison::{comparison_run, Report};
// Import the table reader - Purpose: Real tables
use conversion_equivalence_gate::prediction_table::prediction_table_parse;
// Import the bound - Purpose: Its own property
use conversion_equivalence_gate::statistics::statistics_upper_bound;
// Import the property tools - Purpose: Random cases
use proptest::prelude::*;

// Define a function called table with rows - Purpose: Write rows as a label table with a slice column
fn table(rows: &[(usize, u8, u8)]) -> String {
    // Join the header and the rows - Purpose: A small comma separated file
    rows.iter().fold(String::from("id,predicted_label,region\n"), |text, (key, answer, region)| format!("{text}e{key},{answer},{region}\n"))
}

// Define a function called report with two row lists - Purpose: Compare them under a fixed budget
fn report(left: &[(usize, u8, u8)], right: &[(usize, u8, u8)]) -> Report {
    // Read the budget - Purpose: Both limits zero
    let budget = budget_parse(br#"{"maximum_flip_rate":0,"maximum_slice_flip_rate":0,"slice_columns":["region"],"minimum_slice_count":1}"#).unwrap();
    // Compare - Purpose: The result under test
    comparison_run(&prediction_table_parse(table(left).as_bytes(), "original").unwrap(), &prediction_table_parse(table(right).as_bytes(), "converted").unwrap(), None, &budget).unwrap()
}

// Define the generated tests - Purpose: Hold for any input
proptest! {
    // Mark as a test - Purpose: Run under the test harness
    #[test]
    // Define the test - Purpose: Identical files never flip
    fn test_identical_files_pass(answers in proptest::collection::vec((0u8..3, 0u8..3), 1..40)) {
        // Build the rows - Purpose: Unique identifiers
        let rows: Vec<(usize, u8, u8)> = answers.iter().enumerate().map(|(key, pair)| (key, pair.0, pair.1)).collect();
        // Compare the file with itself - Purpose: No finding
        prop_assert!(report(&rows, &rows).findings.is_empty());
    }

    // Mark as a test - Purpose: Run under the test harness
    #[test]
    // Define the test - Purpose: Row order never matters and slices add up
    fn test_order_and_totals(answers in proptest::collection::vec((0u8..3, 0u8..3, 0u8..3), 1..40)) {
        // Build the original rows - Purpose: Region from the third number
        let left: Vec<(usize, u8, u8)> = answers.iter().enumerate().map(|(key, triple)| (key, triple.0, triple.2)).collect();
        // Build the converted rows - Purpose: Possibly different answers
        let right: Vec<(usize, u8, u8)> = answers.iter().enumerate().map(|(key, triple)| (key, triple.1, triple.2)).collect();
        // Reverse both files - Purpose: A different order
        let (mut left_reversed, mut right_reversed) = (left.clone(), right.clone());
        // Reverse them - Purpose: Same rows
        left_reversed.reverse(); right_reversed.reverse();
        // Compare both ways - Purpose: Byte equality
        let first = report(&left, &right);
        // Check equal output - Purpose: Deterministic
        prop_assert_eq!(serde_json::to_string(&first).unwrap(), serde_json::to_string(&report(&left_reversed, &right_reversed)).unwrap());
        // Check the slices add up - Purpose: Every example is in one slice
        prop_assert_eq!(first.slices.iter().map(|group| group.flipped).sum::<u64>(), first.overall.flipped);
    }

    // Mark as a test - Purpose: Run under the test harness
    #[test]
    // Define the test - Purpose: The bound is never below the observed rate and falls with more data
    fn test_upper_bound(count in 1u64..200, share in 0.0f64..1.0) {
        // Choose some events - Purpose: At most the count
        let events = (count as f64 * share) as u64;
        // Compute the bound - Purpose: Under test
        let bound = statistics_upper_bound(events, count, 0.95);
        // Check it covers the rate and stays a probability - Purpose: Sane interval
        prop_assert!(bound >= events as f64 / count as f64 && bound <= 1.0);
        // Check ten times the data tightens it - Purpose: More evidence, less doubt
        prop_assert!(statistics_upper_bound(events * 10, count * 10, 0.95) <= bound + 1e-9);
    }
}
