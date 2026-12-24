// Import the budget reader - Purpose: Compare it with the schema
use conversion_equivalence_gate::budget::budget_parse;
// Import the program entry - Purpose: Produce real outputs
use conversion_equivalence_gate::command_line::command_line_execute;
// Import the local storage - Purpose: Read committed examples
use conversion_equivalence_gate::storage_adapter::LocalStorage;

// Define a function called schema with a name - Purpose: Load one published schema
fn schema(name: &str) -> jsonschema::Validator {
    // Read and compile it - Purpose: A broken schema fails here
    jsonschema::validator_for(&serde_json::from_str(&std::fs::read_to_string(format!("schemas/{name}.schema.json")).unwrap()).unwrap()).unwrap()
}

// Mark as a test - Purpose: Run under the test harness
#[test]
// Define the test - Purpose: Every recorded JSON output matches its published schema
fn test_outputs_match_schemas() {
    // Load both schemas - Purpose: Reports and errors
    let (report, error) = (schema("comparison_report"), schema("error_response"));
    // Count what was checked - Purpose: Prove the loop did work
    let (mut reports, mut errors) = (0, 0);
    // Loop block: for each case with JSON output, validate it - Purpose: Real program bytes
    for entry in std::fs::read_dir("conformance/cases").unwrap() {
        // Read the recorded output - Purpose: Already proved equal to the program by the conformance test
        let text = std::fs::read_to_string(entry.unwrap().path().join("expected_output.txt")).unwrap();
        // Conditional block: only JSON documents are validated - Purpose: Text output has no schema
        let Ok(document) = serde_json::from_str::<serde_json::Value>(&text) else { continue };
        // Conditional block: choose the schema by shape - Purpose: Two document kinds plus the small validity answer
        if document.get("verdict").is_some() { assert!(report.is_valid(&document), "{text}"); reports += 1; } else if document.get("error").is_some() { assert!(error.is_valid(&document), "{text}"); errors += 1; }
    }
    // Check both kinds were seen - Purpose: No empty proof
    assert!(reports >= 3 && errors >= 1, "{reports} {errors}");
}

// Mark as a test - Purpose: Run under the test harness
#[test]
// Define the test - Purpose: The budget schema and the program agree
fn test_budget_schema_agrees_with_program() {
    // Load the schema - Purpose: Under test
    let published = schema("budget");
    // Loop block: for each sample, both must give the same verdict - Purpose: No drift between them
    for text in [r#"{"maximum_flip_rate":0.1}"#, r#"{"maximum_absolute_difference":0}"#, r#"{"maximum_slice_flip_rate":0.1,"slice_columns":["r"],"tie_rule":"tie_is_flip","small_slice_action":"warn","confidence_level":0.95,"sample_is_sealed":true}"#, "{}", r#"{"maximum_flip_rate":1.5}"#, r#"{"maximum_flip_rate":0.1,"extra":1}"#, r#"{"maximum_slice_flip_rate":0.1}"#, r#"{"maximum_slice_flip_rate":0.1,"slice_columns":[]}"#, r#"{"maximum_flip_rate":0.1,"minimum_slice_count":0}"#, r#"{"maximum_flip_rate":0.1,"confidence_level":0}"#, r#"{"maximum_flip_rate":0.1,"tie_rule":"random"}"#, r#"{"maximum_flip_rate":0.1,"slice_columns":["r","r"]}"#] {
        // Compare the two verdicts - Purpose: Agreement
        assert_eq!(published.is_valid(&serde_json::from_str(text).unwrap()), budget_parse(text.as_bytes()).is_ok(), "{text}");
    }
}

// Mark as a test - Purpose: Run under the test harness
#[test]
// Define the test - Purpose: Every shipped example budget is accepted
fn test_check_schema_accepts_shipped_budgets() {
    // Run the command on the shipped slice budget - Purpose: The example must work
    let arguments: Vec<String> = ["conversion_equivalence_gate", "check_schema", "--budget", "conformance/inputs/slice_budget.json"].iter().map(|text| text.to_string()).collect();
    // Check success - Purpose: Exit zero
    assert_eq!(command_line_execute(&arguments, &LocalStorage, &mut Vec::new(), &mut Vec::new()), 0);
}
