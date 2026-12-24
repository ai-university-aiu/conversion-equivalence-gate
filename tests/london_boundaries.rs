// Import the command line - Purpose: The boundary under test
use conversion_equivalence_gate::command_line::command_line_execute;
// Import the location parser - Purpose: Check the four address forms
use conversion_equivalence_gate::location::{location_parse, LocationPlatform};
// Import the storage types - Purpose: The fake and the real adapter
use conversion_equivalence_gate::storage_adapter::{LocalStorage, MemoryStorage, StorageAdapter};

// Define a function called fake with no inputs - Purpose: A memory store holding one passing example
fn fake() -> MemoryStorage {
    // Create the store - Purpose: No disk is touched
    let storage = MemoryStorage::default();
    // Loop block: add each file - Purpose: Inputs of one comparison
    for (name, text) in [("o.csv", "id,predicted_label,region\na,x,n\n"), ("c.csv", "id,predicted_label\na,x\n"), ("b.json", r#"{"maximum_flip_rate":0.1,"minimum_slice_count":1}"#), ("l.csv", "id,label\na,x\n")] {
        // Store the file - Purpose: Readable by name
        storage.files.borrow_mut().insert(name.to_string(), text.as_bytes().to_vec());
    }
    // Return the store - Purpose: Used by the tests
    storage
}

// Define a function called execute with arguments and a storage - Purpose: Run one command and capture both streams
fn execute(line: &str, storage: &dyn StorageAdapter) -> (i32, String, String) {
    // Split the line into arguments - Purpose: No argument here holds a space
    let arguments: Vec<String> = std::iter::once("conversion_equivalence_gate").chain(line.split_whitespace()).map(str::to_string).collect();
    // Create the capture buffers - Purpose: Stand in for the terminal
    let (mut output, mut errors) = (Vec::new(), Vec::new());
    // Run the command - Purpose: The boundary under test
    let code = command_line_execute(&arguments, storage, &mut output, &mut errors);
    // Return code and texts - Purpose: Checked by the tests
    (code, String::from_utf8(output).unwrap(), String::from_utf8(errors).unwrap())
}

// Mark as a test - Purpose: Run under the test harness
#[test]
// Define the test - Purpose: Compare reads exactly the named files and writes the named output
fn test_compare_reads_and_writes_through_storage() {
    // Create the fake - Purpose: It records calls
    let storage = fake();
    // Run with an output location - Purpose: The report goes to storage
    let (code, output, _) = execute("compare --original o.csv --converted c.csv --budget b.json --labels l.csv --format json --output r.json", &storage);
    // Check success and a quiet terminal - Purpose: Everything went to the file
    assert_eq!((code, output.as_str()), (0, ""));
    // Check the conversation - Purpose: Budget first, then tables, then the report
    assert_eq!(*storage.calls.borrow(), ["read b.json", "read o.csv", "read c.csv", "read l.csv", "write r.json"]);
}

// Mark as a test - Purpose: Run under the test harness
#[test]
// Define the test - Purpose: A bad budget stops before any table is read
fn test_bad_budget_reads_nothing_else() {
    // Create the fake - Purpose: It records calls
    let storage = fake();
    // Spoil the budget - Purpose: No limit declared
    storage.files.borrow_mut().insert("b.json".to_string(), b"{}".to_vec());
    // Run - Purpose: Expect refusal
    let (code, output, errors) = execute("compare --original o.csv --converted c.csv --budget b.json", &storage);
    // Check the code and streams - Purpose: Errors never mix with output
    assert!(code == 2 && output.is_empty() && errors.contains("no limit"));
    // Check only the budget was read - Purpose: Fail early
    assert_eq!(*storage.calls.borrow(), ["read b.json"]);
}

// Mark as a test - Purpose: Run under the test harness
#[test]
// Define the test - Purpose: Exit codes and error documents
fn test_exit_codes() {
    // Create the fake - Purpose: One passing example
    let storage = fake();
    // Missing file - Purpose: Exit code three
    assert_eq!(execute("compare --original none.csv --converted c.csv --budget b.json", &storage).0, 3);
    // Unknown flag - Purpose: Exit code two
    assert_eq!(execute("compare --nonsense", &storage).0, 2);
    // Help - Purpose: Success
    assert_eq!(execute("--help", &storage).0, 0);
    // Writing over an input - Purpose: Refused before anything is lost
    assert_eq!(execute("compare --original o.csv --converted c.csv --budget b.json --output o.csv", &storage).0, 2);
    // Errors in the JSON form - Purpose: Machines can read them
    let (_, _, errors) = execute("compare --original none.csv --converted c.csv --budget b.json --format json", &storage);
    // Check the kind - Purpose: A location error
    assert_eq!(serde_json::from_str::<serde_json::Value>(&errors).unwrap()["error"]["kind"], "location");
}

// Mark as a test - Purpose: Run under the test harness
#[test]
// Define the test - Purpose: The other two commands
fn test_slices_and_check_schema() {
    // Create the fake - Purpose: One passing example
    let storage = fake();
    // Report slices without a budget - Purpose: It gates nothing
    let (code, output, _) = execute("slices --original o.csv --converted c.csv --slice_column region --format json", &storage);
    // Check the verdict and slice - Purpose: Report only
    let report: serde_json::Value = serde_json::from_str(&output).unwrap();
    // Check them - Purpose: One slice marked thin
    assert!(code == 0 && report["verdict"] == "report_only" && report["slices"][0]["too_small"] == true && report["findings"].as_array().unwrap().is_empty());
    // Check a good budget - Purpose: Success
    assert_eq!(execute("check_schema --budget b.json", &storage).0, 0);
    // Check a table given as a budget - Purpose: Schema error
    assert_eq!(execute("check_schema --budget o.csv", &storage).0, 2);
}

// Mark as a test - Purpose: Run under the test harness
#[test]
// Define the test - Purpose: The default adapter refuses cloud addresses and bounds sizes
fn test_local_storage_limits() {
    // A cloud address - Purpose: No cloud part in the plain adapter
    assert!(LocalStorage.storage_adapter_read_bytes("s3://bucket/a.csv", 10).is_err());
    // A file over the limit - Purpose: Refused as a schema error
    assert_eq!(LocalStorage.storage_adapter_read_bytes("Cargo.toml", 10).unwrap_err().kind, conversion_equivalence_gate::error_model::ErrorKind::Configuration);
    // A directory - Purpose: Unreadable
    assert_eq!(LocalStorage.storage_adapter_read_bytes("src", 10).unwrap_err().kind, conversion_equivalence_gate::error_model::ErrorKind::Location);
}

// Mark as a test - Purpose: Run under the test harness
#[test]
// Define the test - Purpose: Four address forms and no traversal
fn test_location_forms() {
    // Local paths stay whole - Purpose: Open source path
    assert_eq!(location_parse("a/b.csv").unwrap().platform, LocationPlatform::Local);
    // Google and Amazon split bucket and path - Purpose: Object stores
    assert_eq!(location_parse("gs://bucket/a/b.csv").unwrap().path, "a/b.csv");
    // Amazon platform - Purpose: Chosen by scheme
    assert_eq!(location_parse("s3://bucket/a").unwrap().platform, LocationPlatform::AmazonWebServices);
    // Azure names its account - Purpose: The documented form
    let azure = location_parse("abfss://box@acct.dfs.core.windows.net/a.csv").unwrap();
    // Check the parts - Purpose: Container and account
    assert_eq!((azure.container.as_str(), azure.account.as_str()), ("box", "acct"));
    // Loop block: refuse bad addresses - Purpose: Never guess or climb out
    for bad in ["", "gs://", "s3://bucket", "s3://bucket/../a", "s3://bucket/a//b", "gs://user@bucket/a", "abfss://box@evil.example/a"] {
        // Check refusal - Purpose: Exit code three
        assert!(location_parse(bad).is_err(), "{bad}");
    }
}

// Mark as a test - Purpose: Run under the test harness
#[test]
// Define the test - Purpose: A repeated slice column would count examples twice and is refused
fn test_repeated_slice_column_is_refused() {
    // Name one column twice - Purpose: Expect a schema error
    assert_eq!(execute("slices --original o.csv --converted c.csv --slice_column region --slice_column region", &fake()).0, 2);
}
