// Import the error helpers - Purpose: Report unreadable and oversized files
use crate::error_model::{error_model_configuration, error_model_location, GateError, Outcome};
// Import the location parser - Purpose: Refuse cloud addresses honestly
use crate::location::{location_parse, LocationPlatform};
// Import interior mutability - Purpose: The fake records its calls
use std::cell::RefCell;
// Import the ordered map - Purpose: The fake holds files
use std::collections::BTreeMap;
// Import reading - Purpose: Bounded reads
use std::io::Read;

// Define the trait called StorageAdapter - Purpose: The only door to stored files
pub trait StorageAdapter {
    // Declare reading with a size limit - Purpose: Fetch one file without unbounded memory
    fn storage_adapter_read_bytes(&self, location: &str, maximum: u64) -> Outcome<Vec<u8>>;
    // Declare writing - Purpose: Store a report
    fn storage_adapter_write_bytes(&self, location: &str, bytes: &[u8]) -> Outcome<()>;
}

// Define a function called storage_adapter_too_large with a location and a limit - Purpose: One wording for oversized files
pub fn storage_adapter_too_large(location: &str, maximum: u64) -> GateError {
    // Return the error - Purpose: A size limit is a schema error
    error_model_configuration(format!("the file {location} is larger than the limit of {maximum} bytes"))
}

// Define the structure called LocalStorage - Purpose: The always built local file adapter
pub struct LocalStorage;

// Define a function called storage_adapter_local_path with a location - Purpose: Refuse cloud addresses in the plain adapter
fn storage_adapter_local_path(location: &str) -> Outcome<String> {
    // Parse the location - Purpose: Learn its platform
    let parsed = location_parse(location)?;
    // Conditional block: cloud addresses need the cloud feature - Purpose: Say how to get it
    if parsed.platform != LocationPlatform::Local { return Err(error_model_location(format!("the location {location} needs a build with the feature cloud_storage"))); }
    // Return the path - Purpose: Hand it on
    Ok(parsed.path)
}

// Implement the local adapter - Purpose: Read and write ordinary files
impl StorageAdapter for LocalStorage {
    // Define reading - Purpose: Read at most one byte past the limit
    fn storage_adapter_read_bytes(&self, location: &str, maximum: u64) -> Outcome<Vec<u8>> {
        // Build the failure wording - Purpose: Shared by each step
        let fail = |error: std::io::Error| error_model_location(format!("cannot read {location}: {}", error.kind()));
        // Open the file - Purpose: A missing file is unreadable input
        let file = std::fs::File::open(storage_adapter_local_path(location)?).map_err(fail)?;
        // Create the buffer - Purpose: Collect the bytes
        let mut bytes = Vec::new();
        // Read up to one past the limit - Purpose: Detect oversized and endless inputs
        file.take(maximum + 1).read_to_end(&mut bytes).map_err(fail)?;
        // Conditional block: refuse an oversized file - Purpose: Bound memory use
        if bytes.len() as u64 > maximum { return Err(storage_adapter_too_large(location, maximum)); }
        // Return the bytes - Purpose: Hand them on
        Ok(bytes)
    }
    // Define writing - Purpose: Write one file
    fn storage_adapter_write_bytes(&self, location: &str, bytes: &[u8]) -> Outcome<()> {
        // Write the file - Purpose: A failure is exit code three
        std::fs::write(storage_adapter_local_path(location)?, bytes).map_err(|error| error_model_location(format!("cannot write {location}: {}", error.kind())))
    }
}

// Derive an empty value - Purpose: Tests start with no files
#[derive(Default)]
// Define the structure called MemoryStorage - Purpose: A fake that records every call
pub struct MemoryStorage {
    // Field holding the files - Purpose: Location to bytes
    pub files: RefCell<BTreeMap<String, Vec<u8>>>,
    // Field holding the calls - Purpose: London School tests read them
    pub calls: RefCell<Vec<String>>,
}

// Implement the fake adapter - Purpose: Run without a disk
impl StorageAdapter for MemoryStorage {
    // Define reading - Purpose: Record and return
    fn storage_adapter_read_bytes(&self, location: &str, maximum: u64) -> Outcome<Vec<u8>> {
        // Record the call - Purpose: Tests check it
        self.calls.borrow_mut().push(format!("read {location}"));
        // Find the file - Purpose: Missing is a location error
        let bytes = self.files.borrow().get(location).cloned().ok_or_else(|| error_model_location(format!("cannot read {location}")))?;
        // Conditional block: apply the same limit - Purpose: Behave like the real adapter
        if bytes.len() as u64 > maximum { return Err(storage_adapter_too_large(location, maximum)); }
        // Return the bytes - Purpose: Hand them on
        Ok(bytes)
    }
    // Define writing - Purpose: Record and keep
    fn storage_adapter_write_bytes(&self, location: &str, bytes: &[u8]) -> Outcome<()> {
        // Record the call - Purpose: Tests check it
        self.calls.borrow_mut().push(format!("write {location}"));
        // Keep the bytes - Purpose: Later reads see them
        self.files.borrow_mut().insert(location.to_string(), bytes.to_vec());
        // Report success - Purpose: Memory cannot fail
        Ok(())
    }
}
