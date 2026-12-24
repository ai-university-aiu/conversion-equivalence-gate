// Build these tests only with the feature - Purpose: The default build has no cloud code
#![cfg(feature = "cloud_storage")]
// Import the adapter - Purpose: Under test
use conversion_equivalence_gate::cloud_storage::{CloudStorage, CloudStoreFactory};
// Import the command line - Purpose: Run whole commands against the adapter
use conversion_equivalence_gate::command_line::command_line_execute;
// Import the errors - Purpose: Check kinds
use conversion_equivalence_gate::error_model::{error_model_location, ErrorKind, Outcome};
// Import the location type - Purpose: The factory receives it
use conversion_equivalence_gate::location::ParsedLocation;
// Import the storage trait - Purpose: Call through the one door
use conversion_equivalence_gate::storage_adapter::StorageAdapter;
// Import the in memory store - Purpose: A fake cloud with no network
use object_store::memory::InMemory;
// Import the store trait - Purpose: The common type
use object_store::ObjectStore;
// Import shared pointers and interior mutability - Purpose: The fake records what was opened
use std::{cell::RefCell, rc::Rc, sync::Arc};

// Define the structure called FakeFactory - Purpose: One memory store and a record of openings
struct FakeFactory { store: Arc<InMemory>, opened: Rc<RefCell<Vec<String>>> }

// Implement the factory - Purpose: Hand out the fake store
impl CloudStoreFactory for FakeFactory {
    // Define opening - Purpose: Record the container, and refuse the one named refused
    fn cloud_storage_open_store(&self, location: &ParsedLocation) -> Outcome<Arc<dyn ObjectStore>> {
        // Record the request - Purpose: Checked by the tests
        self.opened.borrow_mut().push(location.container.clone());
        // Conditional block: play an unreachable store - Purpose: Test the failure path
        if location.container == "refused" { return Err(error_model_location("no credentials")); }
        // Return the fake - Purpose: Shared contents
        Ok(self.store.clone())
    }
}

// Define a function called adapter with no inputs - Purpose: A cloud adapter over the fake
fn adapter() -> (CloudStorage, Rc<RefCell<Vec<String>>>) {
    // Create the record - Purpose: Openings
    let opened = Rc::new(RefCell::new(Vec::new()));
    // Build the adapter - Purpose: With the fake factory
    let storage = CloudStorage::cloud_storage_new(Box::new(FakeFactory { store: Arc::new(InMemory::new()), opened: opened.clone() })).unwrap();
    // Return both - Purpose: Used by the tests
    (storage, opened)
}

// Mark as a test - Purpose: Run under the test harness
#[test]
// Define the test - Purpose: All three address forms read and write through one store per container
fn test_write_read_round_trip_and_limits() {
    // Create the adapter - Purpose: Fake cloud
    let (storage, opened) = adapter();
    // Loop block: for each address form, write and read back - Purpose: Same behavior everywhere
    for address in ["gs://one/a.csv", "s3://two/a.csv", "abfss://three@account.dfs.core.windows.net/a.csv"] {
        // Write the object - Purpose: Store bytes
        storage.storage_adapter_write_bytes(address, b"hello").unwrap();
        // Read it back - Purpose: Same bytes
        assert_eq!(storage.storage_adapter_read_bytes(address, 5).unwrap(), b"hello");
        // Refuse it under a smaller limit - Purpose: Bounded reads
        assert_eq!(storage.storage_adapter_read_bytes(address, 4).unwrap_err().kind, ErrorKind::Configuration);
    }
    // Check one opening per container - Purpose: Stores are reused
    assert_eq!(*opened.borrow(), ["one", "two", "three"]);
    // A missing object and an unreachable store - Purpose: Exit code three
    assert!(["gs://one/none.csv", "gs://refused/a.csv"].iter().all(|address| storage.storage_adapter_read_bytes(address, 10).unwrap_err().kind == ErrorKind::Location));
}

// Mark as a test - Purpose: Run under the test harness
#[test]
// Define the test - Purpose: A whole comparison runs from and to cloud addresses
fn test_command_line_over_cloud_addresses() {
    // Create the adapter - Purpose: Fake cloud
    let (storage, _) = adapter();
    // Loop block: store the inputs - Purpose: One per platform
    for (address, file) in [("gs://b/o.csv", "region_original.csv"), ("s3://b/c.csv", "region_converted.csv"), ("s3://b/budget.json", "slice_budget.json")] {
        // Upload the committed example - Purpose: Same bytes as the local case
        storage.storage_adapter_write_bytes(address, &std::fs::read(format!("conformance/inputs/{file}")).unwrap()).unwrap();
    }
    // Build the arguments - Purpose: Write the report to the third platform
    let arguments: Vec<String> = "gate compare --original gs://b/o.csv --converted s3://b/c.csv --budget s3://b/budget.json --output abfss://r@account.dfs.core.windows.net/report.txt".split(' ').map(str::to_string).collect();
    // Run - Purpose: Under test
    assert_eq!(command_line_execute(&arguments, &storage, &mut Vec::new(), &mut Vec::new()), 1);
    // Compare with the local recorded answer - Purpose: Same result on every platform
    assert_eq!(storage.storage_adapter_read_bytes("abfss://r@account.dfs.core.windows.net/report.txt", 100_000).unwrap(), std::fs::read("conformance/cases/compare_slice_fails/expected_output.txt").unwrap());
}
