// Import the error helpers - Purpose: Report unreachable stores
use crate::error_model::{error_model_location, GateError, Outcome};
// Import the location parser - Purpose: Choose the platform
use crate::location::{location_parse, LocationPlatform, ParsedLocation};
// Import the storage door - Purpose: The cloud adapter is one more implementation
use crate::storage_adapter::{storage_adapter_too_large, LocalStorage, StorageAdapter};
// Import the three vendor builders - Purpose: This module is the only place a vendor is named
use object_store::{aws::AmazonS3Builder, azure::MicrosoftAzureBuilder, gcp::GoogleCloudStorageBuilder};
// Import the store traits - Purpose: One interface for all three
use object_store::{path::Path, ObjectStore, ObjectStoreExt};
// Import the stream helper - Purpose: Read a body piece by piece
use futures::StreamExt;
// Import shared pointers - Purpose: Stores are reused
use std::sync::Arc;
// Import the map and interior mutability - Purpose: Cache one store per container
use std::{cell::RefCell, collections::BTreeMap};

// Define the trait called CloudStoreFactory - Purpose: Let tests hand in a fake store
pub trait CloudStoreFactory {
    // Declare opening - Purpose: Give the store that serves one address
    fn cloud_storage_open_store(&self, location: &ParsedLocation) -> Outcome<Arc<dyn ObjectStore>>;
}

// Define the structure called EnvironmentStores - Purpose: Real stores configured by the standard environment variables
pub struct EnvironmentStores;

// Implement the factory - Purpose: Each platform uses its own standard credential search
impl CloudStoreFactory for EnvironmentStores {
    // Define opening - Purpose: Build the store for the platform of the address
    fn cloud_storage_open_store(&self, location: &ParsedLocation) -> Outcome<Arc<dyn ObjectStore>> {
        // Build the safe wording - Purpose: Library error text could name a credential file
        let refuse = || error_model_location(format!("the store for container {} could not be set up; check the standard credentials and settings", location.container));
        // Match the platform - Purpose: One builder each
        Ok(match location.platform {
            // Arm for Google - Purpose: Honor the standard emulator variable
            LocationPlatform::GoogleCloud => {
                // Start from the environment - Purpose: Standard settings
                let mut builder = GoogleCloudStorageBuilder::from_env().with_bucket_name(&location.container);
                // Read the emulator variable - Purpose: A local look-alike for tests
                let host = std::env::var("STORAGE_EMULATOR_HOST").unwrap_or_default();
                // Conditional block: point at the look-alike - Purpose: Send it no real credential
                if !host.is_empty() {
                    // Add a scheme to a bare host - Purpose: Both spellings are common
                    let base = if host.contains("://") { host } else { format!("http://{host}") };
                    // Make a placeholder credential - Purpose: Uploads ask for one and no real one may be searched for
                    let placeholder = Arc::new(object_store::StaticCredentialProvider::new(object_store::gcp::GcpCredential { bearer: "local-emulator-placeholder".to_string() }));
                    // Redirect the builder - Purpose: Unsigned requests to the look-alike
                    builder = builder.with_base_url(&base).with_skip_signature(true).with_credentials(placeholder);
                }
                // Finish the store - Purpose: Report failures safely
                Arc::new(builder.build().map_err(|_| refuse())?)
            }
            // Arm for Amazon - Purpose: Standard variables only
            LocationPlatform::AmazonWebServices => Arc::new(AmazonS3Builder::from_env().with_bucket_name(&location.container).build().map_err(|_| refuse())?),
            // Arm for Azure - Purpose: An account in the address wins over the environment
            LocationPlatform::MicrosoftAzure => {
                // Start from the environment - Purpose: Standard settings
                let mut builder = MicrosoftAzureBuilder::from_env().with_container_name(&location.container);
                // Conditional block: add the named account - Purpose: The address is explicit
                if !location.account.is_empty() { builder = builder.with_account(&location.account); }
                // Finish the store - Purpose: Report failures safely
                Arc::new(builder.build().map_err(|_| refuse())?)
            }
            // Arm for local paths - Purpose: They never reach a cloud store
            LocationPlatform::Local => return Err(refuse()),
        })
    }
}

// Define a function called cloud_storage_fail with a verb, an address and a library error - Purpose: A safe fixed reason
fn cloud_storage_fail(verb: &str, location: &str, error: &object_store::Error) -> GateError {
    // Choose the reason - Purpose: Never copy library text that may hold secrets
    let reason = match error { object_store::Error::NotFound { .. } => "the object was not found", object_store::Error::PermissionDenied { .. } | object_store::Error::Unauthenticated { .. } => "access was denied or credentials are missing", _ => "the store could not be reached or refused the request" };
    // Return the error - Purpose: Exit code three
    error_model_location(format!("cannot {verb} {location}: {reason}"))
}

// Define the structure called CloudStorage - Purpose: Serve local paths and the three cloud forms
pub struct CloudStorage {
    // Field holding the factory - Purpose: Where stores come from
    factory: Box<dyn CloudStoreFactory>,
    // Field holding the runtime - Purpose: Turn asynchronous store calls into ordinary ones
    runtime: tokio::runtime::Runtime,
    // Field holding opened stores - Purpose: One per platform and container
    stores: RefCell<BTreeMap<String, Arc<dyn ObjectStore>>>,
}

// Implement construction and lookup - Purpose: Keep the adapter short
impl CloudStorage {
    // Define a function called cloud_storage_new with a factory - Purpose: Build the adapter
    pub fn cloud_storage_new(factory: Box<dyn CloudStoreFactory>) -> Outcome<CloudStorage> {
        // Build a one thread runtime - Purpose: No extra workers are needed
        let runtime = tokio::runtime::Builder::new_current_thread().enable_all().build().map_err(|_| error_model_location("the runtime for cloud storage could not be started"))?;
        // Return the adapter - Purpose: Ready to use
        Ok(CloudStorage { factory, runtime, stores: RefCell::new(BTreeMap::new()) })
    }

    // Define a function called cloud_storage_open with a parsed address and its text - Purpose: Find the store and the object path
    fn cloud_storage_open(&self, parsed: &ParsedLocation, location: &str) -> Outcome<(Arc<dyn ObjectStore>, Path)> {
        // Parse the object path - Purpose: Refuse names the store cannot accept
        let path = Path::parse(&parsed.path).map_err(|_| error_model_location(format!("the location {location} has a path the store cannot accept")))?;
        // Name the cache entry - Purpose: Containers differ by platform and account
        let key = format!("{:?} {} {}", parsed.platform, parsed.account, parsed.container);
        // Look in the cache - Purpose: Reuse an opened store
        let found = self.stores.borrow().get(&key).cloned();
        // Open the store when new - Purpose: Ask the factory
        let store = match found { Some(store) => store, None => self.factory.cloud_storage_open_store(parsed)? };
        // Remember it - Purpose: Later calls reuse it
        self.stores.borrow_mut().insert(key, store.clone());
        // Return both - Purpose: Ready for a request
        Ok((store, path))
    }
}

// Implement the storage door - Purpose: One interface for every location
impl StorageAdapter for CloudStorage {
    // Define reading - Purpose: Fetch one object and stop past the limit
    fn storage_adapter_read_bytes(&self, location: &str, maximum: u64) -> Outcome<Vec<u8>> {
        // Parse the address - Purpose: Learn the platform
        let parsed = location_parse(location)?;
        // Conditional block: local paths use the local adapter - Purpose: Unchanged behavior
        if parsed.platform == LocationPlatform::Local { return LocalStorage.storage_adapter_read_bytes(location, maximum); }
        // Find the store - Purpose: Prepare the request
        let (store, path) = self.cloud_storage_open(&parsed, location)?;
        // Stream the body - Purpose: An oversized object is never held whole
        self.runtime.block_on(async {
            // Start the download - Purpose: Failures are location errors
            let mut stream = store.get(&path).await.map_err(|error| cloud_storage_fail("read", location, &error))?.into_stream();
            // Create the buffer - Purpose: Collect the pieces
            let mut bytes = Vec::new();
            // Loop block: add each piece and check the limit - Purpose: Bound memory use
            while let Some(piece) = stream.next().await {
                // Add the piece - Purpose: Failures are location errors
                bytes.extend_from_slice(&piece.map_err(|error| cloud_storage_fail("read", location, &error))?);
                // Conditional block: stop past the limit - Purpose: Same rule as local files
                if bytes.len() as u64 > maximum { return Err(storage_adapter_too_large(location, maximum)); }
            }
            // Return the bytes - Purpose: Hand them on
            Ok(bytes)
        })
    }
    // Define writing - Purpose: Store one object
    fn storage_adapter_write_bytes(&self, location: &str, bytes: &[u8]) -> Outcome<()> {
        // Parse the address - Purpose: Learn the platform
        let parsed = location_parse(location)?;
        // Conditional block: local paths use the local adapter - Purpose: Unchanged behavior
        if parsed.platform == LocationPlatform::Local { return LocalStorage.storage_adapter_write_bytes(location, bytes); }
        // Find the store - Purpose: Prepare the request
        let (store, path) = self.cloud_storage_open(&parsed, location)?;
        // Upload the bytes - Purpose: Failures are location errors
        self.runtime.block_on(store.put(&path, bytes.to_vec().into())).map(|_| ()).map_err(|error| cloud_storage_fail("write", location, &error))
    }
}
