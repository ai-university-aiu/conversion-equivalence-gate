// Import the budget reader - Purpose: Real budgets in every test
use conversion_equivalence_gate::budget::budget_parse;
// Import the comparison - Purpose: The core under test
use conversion_equivalence_gate::comparison::{comparison_run, Report};
// Import the error kinds - Purpose: Check refusals
use conversion_equivalence_gate::error_model::{ErrorKind, Outcome};
// Import the table readers - Purpose: Real tables in every test
use conversion_equivalence_gate::prediction_table::{prediction_table_parse, prediction_table_parse_labels};
// Import the bound - Purpose: Check it against known values
use conversion_equivalence_gate::statistics::statistics_upper_bound;

// Define a function called run with two tables, optional labels and a budget - Purpose: One whole comparison from text
fn run(original: &str, converted: &str, labels: Option<&str>, budget: &str) -> Outcome<Report> {
    // Read the budget - Purpose: Refusals surface here
    let budget = budget_parse(budget.as_bytes())?;
    // Read the original table - Purpose: Left side
    let left = prediction_table_parse(original.as_bytes(), "original")?;
    // Read the converted table - Purpose: Right side
    let right = prediction_table_parse(converted.as_bytes(), "converted")?;
    // Read the labels when given - Purpose: Known right answers
    let truth = labels.map(|text| prediction_table_parse_labels(text.as_bytes(), "labels")).transpose()?;
    // Compare them - Purpose: The result under test
    comparison_run(&left, &right, truth.as_ref(), &budget)
}

// Define a function called region_pair with no inputs - Purpose: One hundred examples where one small region of three has one changed answer
fn region_pair() -> (String, String) {
    // Start both files with a header - Purpose: Label form with a slice column
    let (mut original, mut converted) = (String::from("id,predicted_label,region\n"), String::from("id,predicted_label\n"));
    // Loop block: for each example, add a row - Purpose: The last three are the small region
    for number in 0..100 {
        // Name the region - Purpose: Ninety seven north and three south
        let region = if number < 97 { "north" } else { "south" };
        // Add the original row - Purpose: Always the same answer
        original.push_str(&format!("e{number:03},cat,{region}\n"));
        // Add the converted row - Purpose: Only one southern answer changes
        converted.push_str(&format!("e{number:03},{}\n", if number == 99 { "dog" } else { "cat" }));
    }
    // Return the pair - Purpose: Used by several tests
    (original, converted)
}

// Mark as a test - Purpose: Run under the test harness
#[test]
// Define the test - Purpose: The founding example passes overall and fails by slice
fn test_small_region_is_caught() {
    // Make the files - Purpose: One flip in three
    let (original, converted) = region_pair();
    // Run with an overall limit only - Purpose: It hides the harm
    let loose = run(&original, &converted, None, r#"{"maximum_flip_rate":0.02}"#).unwrap();
    // Check it passes - Purpose: One percent overall
    assert!(loose.findings.is_empty() && loose.verdict == "within_budget");
    // Run with a slice limit - Purpose: It shows the harm
    let strict = run(&original, &converted, None, r#"{"maximum_slice_flip_rate":0.02,"slice_columns":["region"],"minimum_slice_count":2}"#).unwrap();
    // Check the finding names the region - Purpose: Exactly one finding
    assert_eq!(strict.findings.len(), 1);
    // Check its value - Purpose: South
    assert_eq!(strict.findings[0].slice_value.as_deref(), Some("south"));
    // Check the rate - Purpose: One third
    assert_eq!(strict.findings[0].value, Some(1.0 / 3.0));
}

// Mark as a test - Purpose: Run under the test harness
#[test]
// Define the test - Purpose: A thin slice never passes silently
fn test_thin_slice_fails_or_warns() {
    // Use identical files - Purpose: No flips at all
    let original = "id,predicted_label,region\na,x,north\n";
    // Run with the default action - Purpose: Fail
    let failed = run(original, original, None, r#"{"maximum_slice_flip_rate":0.5,"slice_columns":["region"]}"#).unwrap();
    // Check the finding - Purpose: Too small
    assert_eq!(failed.findings[0].kind, "slice_too_small");
    // Run with warnings - Purpose: Chosen by the budget
    let warned = run(original, original, None, r#"{"maximum_slice_flip_rate":0.5,"slice_columns":["region"],"small_slice_action":"warn"}"#).unwrap();
    // Check it passes with a warning - Purpose: Said aloud
    assert!(warned.findings.is_empty() && warned.warnings.iter().any(|warning| warning.kind == "slice_too_small"));
}

// Mark as a test - Purpose: Run under the test harness
#[test]
// Define the test - Purpose: A rate equal to the limit is within budget
fn test_limit_is_strict() {
    // One flip in two - Purpose: Rate one half
    let report = run("id,predicted_label\na,x\nb,x\n", "id,predicted_label\nb,y\na,x\n", None, r#"{"maximum_flip_rate":0.5,"minimum_slice_count":1}"#).unwrap();
    // Check it passes - Purpose: Not strictly greater
    assert!(report.findings.is_empty());
}

// Mark as a test - Purpose: Run under the test harness
#[test]
// Define the test - Purpose: Negative and positive flips are told apart
fn test_negative_flips_need_labels() {
    // Two changed answers - Purpose: One breaks, one fixes
    let report = run("id,predicted_label\na,x\nb,y\n", "id,predicted_label\na,y\nb,x\n", Some("id,label\na,x\nb,x\n"), r#"{"maximum_negative_flip_rate":0.4,"minimum_slice_count":1}"#).unwrap();
    // Check the counts - Purpose: One each
    assert_eq!((report.overall.negative_flips, report.overall.positive_flips), (Some(1), Some(1)));
    // Check the finding - Purpose: Half is over the limit
    assert_eq!(report.findings[0].measure, Some("negative_flip_rate"));
    // Check that the same budget without labels is refused - Purpose: It could not be applied
    assert_eq!(run("id,predicted_label\na,x\n", "id,predicted_label\na,x\n", None, r#"{"maximum_negative_flip_rate":0.4}"#).unwrap_err().kind, ErrorKind::Configuration);
}

// Mark as a test - Purpose: Run under the test harness
#[test]
// Define the test - Purpose: Numeric movement is limited even when no answer changes
fn test_absolute_difference() {
    // Scores move by a quarter - Purpose: Same decision
    let report = run("id,score\na,0.75\n", "id,score\na,1.0\n", None, r#"{"maximum_absolute_difference":0.2}"#).unwrap();
    // Check the figures - Purpose: No flip, one finding
    assert_eq!((report.overall.flipped, report.overall.maximum_absolute_difference, report.findings.len()), (0, Some(0.25), 1));
    // Check that label files cannot carry this limit - Purpose: There are no numbers
    assert_eq!(run("id,predicted_label\na,x\n", "id,predicted_label\na,x\n", None, r#"{"maximum_absolute_difference":0.2}"#).unwrap_err().kind, ErrorKind::Configuration);
}

// Mark as a test - Purpose: Run under the test harness
#[test]
// Define the test - Purpose: Class columns are matched by name and ties follow the declared rule
fn test_ties_and_column_order() {
    // Columns swapped in the converted file - Purpose: Names decide, order does not
    let original = "id,score_cat,score_dog\na,0.5,0.5\n";
    // Converted picks dog - Purpose: Clear winner
    let converted = "id,score_dog,score_cat\na,0.6,0.4\n";
    // Declare a loose budget - Purpose: Only the flip count matters
    let budget = |rule: &str| format!(r#"{{"maximum_flip_rate":1.0,"minimum_slice_count":1,"tie_rule":"{rule}"}}"#);
    // Count flips under each rule - Purpose: First column picks cat, last picks dog, tie counts
    let flips: Vec<u64> = ["first_column", "last_column", "tie_is_flip"].iter().map(|rule| run(original, converted, None, &budget(rule)).unwrap().overall.flipped).collect();
    // Check them - Purpose: One, none, one
    assert_eq!(flips, vec![1, 0, 1]);
}

// Mark as a test - Purpose: Run under the test harness
#[test]
// Define the test - Purpose: A broken number is a finding and never passes
fn test_non_finite_score() {
    // The converted score is not a number - Purpose: A real conversion defect
    let report = run("id,score\na,0.9\n", "id,score\na,nan\n", None, r#"{"maximum_flip_rate":1.0,"minimum_slice_count":1}"#).unwrap();
    // Check the finding and the flip - Purpose: Both are recorded
    assert_eq!((report.findings[0].kind, report.findings[0].identifiers.clone(), report.overall.flipped), ("non_finite_output", vec!["a".to_string()], 1));
}

// Mark as a test - Purpose: Run under the test harness
#[test]
// Define the test - Purpose: Inputs that cannot be compared are refused
fn test_refusals() {
    // A small good budget - Purpose: Only the tables are wrong
    let budget = r#"{"maximum_flip_rate":0.1}"#;
    // A good table - Purpose: The partner of each bad one
    let good = "id,predicted_label\na,x\n";
    // Loop block: for each bad table, expect a configuration error - Purpose: One rule each
    for bad in ["id,predicted_label\nb,x\n", "id,predicted_label\na,x\na,x\n", "id,score\na,0.1\n", "id,predicted_label,predicted_label\na,x,x\n", "id,predicted_label\na\n", "name,predicted_label\na,x\n", "id,other\na,x\n", "id,predicted_label,score\na,x,1\n", "id,predicted_label\n", "id,predicted_label\na,\n", "id,score\na,high\n"] {
        // Check the kind - Purpose: Exit code two
        assert_eq!(run(good, bad, None, budget).unwrap_err().kind, ErrorKind::Configuration, "{bad:?}");
    }
    // Labels that miss an example - Purpose: Sets must be equal
    assert!(run(good, good, Some("id,label\n"), budget).unwrap_err().message.contains('a'));
    // A label that is no class - Purpose: Catch a wrong naming of answers
    assert!(run("id,score\na,0.9\n", "id,score\na,0.9\n", Some("id,label\na,yes\n"), budget).is_err());
    // A slice value that disagrees - Purpose: The files describe different examples
    assert!(run("id,predicted_label,r\na,x,n\n", "id,predicted_label,r\na,x,s\n", None, r#"{"maximum_slice_flip_rate":0.1,"slice_columns":["r"]}"#).is_err());
    // A slice column that does not exist - Purpose: The limit would never apply
    assert!(run(good, good, None, r#"{"maximum_slice_flip_rate":0.1,"slice_columns":["r"]}"#).is_err());
}

// Mark as a test - Purpose: Run under the test harness
#[test]
// Define the test - Purpose: Bad budgets are refused
fn test_bad_budgets() {
    // Loop block: for each bad budget, expect a configuration error - Purpose: One rule each
    for bad in ["{}", "[]", "{\"maximum_flip_rate\":2}", "{\"maximum_flip_rate\":-0.1}", "{\"maximum_flip_rates\":0.1}", "{\"maximum_flip_rate\":0.1,\"maximum_flip_rate\":0.9}", "{\"maximum_slice_flip_rate\":0.1}", "{\"maximum_flip_rate\":0.1,\"confidence_level\":1}", "{\"maximum_flip_rate\":0.1,\"minimum_slice_count\":0}", "{\"maximum_absolute_difference\":-1}", "{\"maximum_flip_rate\":0.1,\"positive_label\":\"0\"}", "not json"] {
        // Check the kind - Purpose: Exit code two
        assert_eq!(budget_parse(bad.as_bytes()).unwrap_err().kind, ErrorKind::Configuration, "{bad}");
    }
}

// Mark as a test - Purpose: Run under the test harness
#[test]
// Define the test - Purpose: The bound agrees with textbook Clopper-Pearson values
fn test_upper_bound_known_values() {
    // No event in ten at ninety five percent - Purpose: One minus the tenth root of one twentieth
    assert!((statistics_upper_bound(0, 10, 0.95) - (1.0 - 0.05_f64.powf(0.1))).abs() < 1e-9);
    // One event in three - Purpose: Published value about 0.8647
    assert!((statistics_upper_bound(1, 3, 0.95) - 0.864650).abs() < 1e-5);
    // All events - Purpose: The bound is one
    assert_eq!(statistics_upper_bound(3, 3, 0.95), 1.0);
}

// Mark as a test - Purpose: Run under the test harness
#[test]
// Define the test - Purpose: An unsealed sample is mentioned
fn test_seal_warning() {
    // A passing run without the declaration - Purpose: Warning present
    let report = run("id,predicted_label\na,x\n", "id,predicted_label\na,x\n", None, r#"{"maximum_flip_rate":0.1,"minimum_slice_count":1}"#).unwrap();
    // Check it - Purpose: Said aloud
    assert!(report.warnings.iter().any(|warning| warning.kind == "sample_not_sealed"));
}

// Mark as a test - Purpose: Run under the test harness
#[test]
// Define the test - Purpose: A difference written as equal to the limit is within budget despite binary rounding
fn test_difference_equal_to_limit_passes() {
    // Eight tenths against seven tenths - Purpose: Binary arithmetic gives slightly more than one tenth
    let report = run("id,score\na,0.8\n", "id,score\na,0.7\n", None, r#"{"maximum_absolute_difference":0.1}"#).unwrap();
    // Check it passes - Purpose: Not exceeded
    assert!(report.findings.is_empty());
}

// Mark as a test - Purpose: Run under the test harness
#[test]
// Define the test - Purpose: A difference too large for a number still exceeds the limit
fn test_overflowing_difference_is_caught() {
    // Two huge scores of opposite sign - Purpose: Their difference overflows
    let report = run("id,score\na,1e308\n", "id,score\na,-1e308\n", None, r#"{"maximum_absolute_difference":1}"#).unwrap();
    // Check the finding and a writable figure - Purpose: Never silently dropped
    assert_eq!((report.findings.len(), report.overall.maximum_absolute_difference, report.overall.mean_absolute_difference), (1, Some(f64::MAX), Some(f64::MAX)));
}
