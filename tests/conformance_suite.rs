// Import the program entry - Purpose: Replay each case through the real command line
use conversion_equivalence_gate::command_line::command_line_execute;
// Import the local storage - Purpose: Cases read committed example files
use conversion_equivalence_gate::storage_adapter::LocalStorage;

// Mark as a test - Purpose: Run under the test harness
#[test]
// Define the test - Purpose: Every case gives its recorded bytes and exit code
fn test_conformance_cases_replay_byte_for_byte() {
    // List the case folders - Purpose: Each holds one command
    let mut cases: Vec<std::path::PathBuf> = std::fs::read_dir("conformance/cases").unwrap().map(|entry| entry.unwrap().path()).collect();
    // Sort them - Purpose: Stable order
    cases.sort();
    // Check there are enough - Purpose: An empty suite proves nothing
    assert!(cases.len() >= 12, "only {} cases", cases.len());
    // Loop block: replay each case - Purpose: The whole suite
    for case in cases {
        // Read the arguments, one per line - Purpose: The recorded command
        let arguments: Vec<String> = std::iter::once("conversion_equivalence_gate".to_string()).chain(std::fs::read_to_string(case.join("arguments.txt")).unwrap().lines().map(str::to_string)).collect();
        // Create the capture buffers - Purpose: Stand in for the terminal
        let (mut output, mut errors) = (Vec::new(), Vec::new());
        // Run the command - Purpose: Under test
        let code = command_line_execute(&arguments, &LocalStorage, &mut output, &mut errors);
        // Read the recorded code - Purpose: The expected status
        let expected_code: i32 = std::fs::read_to_string(case.join("expected_exit_code.txt")).unwrap().trim().parse().unwrap();
        // Check the code - Purpose: As recorded
        assert_eq!(code, expected_code, "{}", case.display());
        // Check the output followed by the errors - Purpose: Byte exact
        assert_eq!(String::from_utf8([output, errors].concat()).unwrap(), std::fs::read_to_string(case.join("expected_output.txt")).unwrap(), "{}", case.display());
    }
}
