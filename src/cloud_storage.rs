// Import the error helpers - Purpose: Map every failure to the location error with exit code three
use crate::error_model::{error_model_location, Outcome};
// Import the location parser - Purpose: Split addresses into platform, container and path
use crate::location::{location_is_ignored, location_parse, LocationPlatform, ParsedLocation};
// Import the local adapter and the trait - Purpose: Local paths keep their exact old behavior
use crate::storage_adapter::{LocalStorage, StorageAdapter};
// Import the object store pieces - Purpose: One open-source interface that all three platforms share
use object_store::{path::Path as ObjectPath, ObjectStore, ObjectStoreExt};
// Import the stream helper - Purpose: Collect a listing into a vector
use futures::TryStreamExt;
// Import interior mutability and maps - Purpose: Cache one store per container
use std::cell::RefCell;
// Import BTreeMap from std - Purpose: Keep the cache in a stable order
use std::collections::BTreeMap;
// Import Arc from std - Purpose: Share one store between calls
use std::sync::Arc;

// Define the trait called CloudStoreFactory - Purpose: The seam where tests replace the real platform with a fake
pub trait CloudStoreFactory {
    // Declare opening a store - Purpose: Turn a parsed cloud location into a store for its container
    fn cloud_storage_open_store(&self, location: &ParsedLocation) -> Outcome<Arc<dyn ObjectStore>>;
}

// Define the structure called EnvironmentStoreFactory - Purpose: The real factory that uses each platform's standard credential search
pub struct EnvironmentStoreFactory;

// Apply the attribute below to the next item - Purpose: Control how the compiler treats it
#[cfg(feature = "google_cloud")]
// Define a function called cloud_storage_google_store with a location - Purpose: Open a Google Cloud store when that feature is built
fn cloud_storage_google_store(location: &ParsedLocation) -> Outcome<Arc<dyn ObjectStore>> {
    // Delegate to the platform file - Purpose: Only that file touches the platform builder
    crate::platform_google_cloud::platform_google_cloud_open_store(&location.container)
}

// Apply the attribute below to the next item - Purpose: Control how the compiler treats it
#[cfg(not(feature = "google_cloud"))]
// Define the same function without the feature - Purpose: Say plainly that the feature is missing
fn cloud_storage_google_store(location: &ParsedLocation) -> Outcome<Arc<dyn ObjectStore>> {
    // Return the refusal - Purpose: Never guess a platform
    Err(error_model_location(&format!("the location {}/ needs the feature google_cloud, which is not built into this program", location.prefix)))
}

// Apply the attribute below to the next item - Purpose: Control how the compiler treats it
#[cfg(feature = "amazon_web_services")]
// Define a function called cloud_storage_amazon_store with a location - Purpose: Open an Amazon store when that feature is built
fn cloud_storage_amazon_store(location: &ParsedLocation) -> Outcome<Arc<dyn ObjectStore>> {
    // Delegate to the platform file - Purpose: Only that file touches the platform builder
    crate::platform_amazon_web_services::platform_amazon_web_services_open_store(&location.container)
}

// Apply the attribute below to the next item - Purpose: Control how the compiler treats it
#[cfg(not(feature = "amazon_web_services"))]
// Define the same function without the feature - Purpose: Say plainly that the feature is missing
fn cloud_storage_amazon_store(location: &ParsedLocation) -> Outcome<Arc<dyn ObjectStore>> {
    // Return the refusal - Purpose: Never guess a platform
    Err(error_model_location(&format!("the location {}/ needs the feature amazon_web_services, which is not built into this program", location.prefix)))
}

// Apply the attribute below to the next item - Purpose: Control how the compiler treats it
#[cfg(feature = "microsoft_azure")]
// Define a function called cloud_storage_azure_store with a location - Purpose: Open an Azure store when that feature is built
fn cloud_storage_azure_store(location: &ParsedLocation) -> Outcome<Arc<dyn ObjectStore>> {
    // Delegate to the platform file - Purpose: Only that file touches the platform builder
    crate::platform_microsoft_azure::platform_microsoft_azure_open_store(&location.container, &location.account)
}

// Apply the attribute below to the next item - Purpose: Control how the compiler treats it
#[cfg(not(feature = "microsoft_azure"))]
// Define the same function without the feature - Purpose: Say plainly that the feature is missing
fn cloud_storage_azure_store(location: &ParsedLocation) -> Outcome<Arc<dyn ObjectStore>> {
    // Return the refusal - Purpose: Never guess a platform
    Err(error_model_location(&format!("the location {}/ needs the feature microsoft_azure, which is not built into this program", location.prefix)))
}

// Implement the factory for the real environment - Purpose: Choose the platform file by the scheme of the address
impl CloudStoreFactory for EnvironmentStoreFactory {
    // Define opening - Purpose: One arm per platform
    fn cloud_storage_open_store(&self, location: &ParsedLocation) -> Outcome<Arc<dyn ObjectStore>> {
        // Conditional block: choose by platform - Purpose: Each platform has its own file
        match location.platform {
            // Arm for Google Cloud - Purpose: gs addresses
            LocationPlatform::GoogleCloud => cloud_storage_google_store(location),
            // Arm for Amazon - Purpose: s3 addresses
            LocationPlatform::AmazonWebServices => cloud_storage_amazon_store(location),
            // Arm for Azure - Purpose: abfss addresses
            LocationPlatform::MicrosoftAzure => cloud_storage_azure_store(location),
            // Arm for local paths - Purpose: They never reach a factory
            LocationPlatform::Local => Err(error_model_location("a local path was given to a cloud store factory")),
        }
    }
}

// Define a function called cloud_storage_reason with an object store error - Purpose: Say what went wrong without copying the error text, which could carry addresses or tokens
pub fn cloud_storage_reason(error: &object_store::Error) -> &'static str {
    // Conditional block: choose by error kind - Purpose: Three plain reasons are enough for the user
    match error {
        // Arm for missing objects - Purpose: Name the common case
        object_store::Error::NotFound { .. } => "the object was not found",
        // Arm for refused access - Purpose: Tell the user to check credentials
        object_store::Error::PermissionDenied { .. } | object_store::Error::Unauthenticated { .. } => "access was denied or credentials are missing",
        // Arm for everything else - Purpose: Unreachable stores and odd failures
        _ => "the store could not be reached or refused the request",
    }
}

// Define the structure called CloudStorage - Purpose: The adapter that serves local paths and all three cloud address forms
pub struct CloudStorage {
    // Field holding the factory - Purpose: Where stores come from
    factory: Box<dyn CloudStoreFactory>,
    // Field holding the runtime - Purpose: A small current-thread runtime that makes the asynchronous store calls synchronous
    runtime: tokio::runtime::Runtime,
    // Field holding the local adapter - Purpose: Local paths are handled exactly as before
    local: LocalStorage,
    // Field holding the cache - Purpose: One store per container
    stores: RefCell<BTreeMap<String, Arc<dyn ObjectStore>>>,
}

// Implement the constructor and helpers - Purpose: Keep the trait implementation short
impl CloudStorage {
    // Define a function called cloud_storage_new with a factory - Purpose: Build the adapter and its runtime
    pub fn cloud_storage_new(factory: Box<dyn CloudStoreFactory>) -> Outcome<CloudStorage> {
        // Build the runtime - Purpose: One thread, no extra workers
        let runtime = tokio::runtime::Builder::new_current_thread().enable_all().build().map_err(|_| error_model_location("the small runtime for cloud storage could not be started"))?;
        // Return the adapter - Purpose: Hand it to the caller
        Ok(CloudStorage { factory, runtime, local: LocalStorage, stores: RefCell::new(BTreeMap::new()) })
    }

    // Define a function called cloud_storage_store with a parsed location - Purpose: Find or open the store for its container
    fn cloud_storage_store(&self, parsed: &ParsedLocation) -> Outcome<Arc<dyn ObjectStore>> {
        // Conditional block: reuse a cached store - Purpose: Open each container once
        if let Some(found) = self.stores.borrow().get(&parsed.prefix) { return Ok(found.clone()); }
        // Open a new store - Purpose: Ask the factory
        let store = self.factory.cloud_storage_open_store(parsed)?;
        // Cache it - Purpose: Later calls reuse it
        self.stores.borrow_mut().insert(parsed.prefix.clone(), store.clone());
        // Return the store - Purpose: Hand it to the caller
        Ok(store)
    }

    // Define a function called cloud_storage_object_path with a parsed location and the text - Purpose: Convert the path into the store's own path type
    fn cloud_storage_object_path(parsed: &ParsedLocation, location: &str) -> Outcome<ObjectPath> {
        // Conditional block: a bare container names no object - Purpose: Reading the container root is a mistake
        if parsed.path.is_empty() { return Err(error_model_location(&format!("the location {location} names a container and no object"))); }
        // Parse the path - Purpose: The store rejects odd characters
        ObjectPath::parse(&parsed.path).map_err(|_| error_model_location(&format!("the location {location} has a path the store cannot accept")))
    }

    // Define a function called cloud_storage_fail with a location, a verb and an error - Purpose: Build the location error with a safe reason
    fn cloud_storage_fail(verb: &str, location: &str, error: &object_store::Error) -> crate::error_model::OperationFingerprintError {
        // Return the error - Purpose: Exit code three naming the location
        error_model_location(&format!("cannot {verb} {location}: {}", cloud_storage_reason(error)))
    }

    // Define a function called cloud_storage_list_keys with a store and a parsed root - Purpose: Collect the sorted object names under a root
    fn cloud_storage_list_keys(&self, store: &Arc<dyn ObjectStore>, parsed: &ParsedLocation) -> Result<Vec<String>, object_store::Error> {
        // Build the optional prefix - Purpose: An empty path lists the whole container
        let prefix = if parsed.path.is_empty() { None } else { Some(ObjectPath::parse(&parsed.path)?) };
        // Run the listing - Purpose: Block until the stream ends
        let metas = self.runtime.block_on(store.list(prefix.as_ref()).try_collect::<Vec<_>>())?;
        // Collect the names - Purpose: Plain strings are easy to sort
        let mut keys: Vec<String> = metas.into_iter().map(|meta| meta.location.to_string()).collect();
        // Sort them - Purpose: Deterministic order independent of the platform
        keys.sort();
        // Return the keys - Purpose: Hand them to the caller
        Ok(keys)
    }
}

// Implement the adapter - Purpose: Serve every location form through the one trait
impl StorageAdapter for CloudStorage {
    // Define reading - Purpose: Fetch one object fully
    fn storage_adapter_read_bytes(&self, location: &str) -> Outcome<Vec<u8>> {
        // Parse the location - Purpose: Learn the platform
        let parsed = location_parse(location)?;
        // Conditional block: local paths use the local adapter - Purpose: Unchanged behavior
        if parsed.platform == LocationPlatform::Local { return self.local.storage_adapter_read_bytes(location); }
        // Open the store and the path - Purpose: Prepare the request
        let (store, path) = (self.cloud_storage_store(&parsed)?, CloudStorage::cloud_storage_object_path(&parsed, location)?);
        // Fetch the bytes - Purpose: Map failures to exit code three
        let bytes = self.runtime.block_on(async { store.get(&path).await?.bytes().await }).map_err(|error| CloudStorage::cloud_storage_fail("read", location, &error))?;
        // Return the bytes - Purpose: Hand them to the core
        Ok(bytes.to_vec())
    }
    // Define writing - Purpose: Store bytes as one object
    fn storage_adapter_write_bytes(&self, location: &str, bytes: &[u8]) -> Outcome<()> {
        // Parse the location - Purpose: Learn the platform
        let parsed = location_parse(location)?;
        // Conditional block: local paths use the local adapter - Purpose: Unchanged behavior
        if parsed.platform == LocationPlatform::Local { return self.local.storage_adapter_write_bytes(location, bytes); }
        // Open the store and the path - Purpose: Prepare the request
        let (store, path) = (self.cloud_storage_store(&parsed)?, CloudStorage::cloud_storage_object_path(&parsed, location)?);
        // Put the bytes - Purpose: Map failures to exit code three
        self.runtime.block_on(store.put(&path, bytes.to_vec().into())).map(|_| ()).map_err(|error| CloudStorage::cloud_storage_fail("write", location, &error))
    }
    // Define listing - Purpose: List objects under a root as full addresses
    fn storage_adapter_list(&self, root: &str, ignore_patterns: &[String]) -> Outcome<Vec<String>> {
        // Parse the root - Purpose: Learn the platform
        let parsed = location_parse(root)?;
        // Conditional block: local paths use the local adapter - Purpose: Unchanged behavior
        if parsed.platform == LocationPlatform::Local { return self.local.storage_adapter_list(root, ignore_patterns); }
        // Open the store - Purpose: Prepare the request
        let store = self.cloud_storage_store(&parsed)?;
        // List the keys - Purpose: Map failures to exit code three
        let keys = self.cloud_storage_list_keys(&store, &parsed).map_err(|error| CloudStorage::cloud_storage_fail("read folder", root, &error))?;
        // Conditional block: nothing under the root is not a folder - Purpose: The local adapter also fails on a missing folder
        if keys.is_empty() { return Err(error_model_location(&format!("cannot read folder {root}: nothing was found under it"))); }
        // Build the relative-path start - Purpose: Ignore patterns apply to paths below the root
        let start = if parsed.path.is_empty() { String::new() } else { format!("{}/", parsed.path) };
        // Filter and rebuild addresses - Purpose: Skip ignored paths and return full addresses that can be read back
        Ok(keys.into_iter().filter(|key| !location_is_ignored(key.strip_prefix(&start).unwrap_or(key), ignore_patterns)).map(|key| format!("{}/{}", parsed.prefix, key)).collect())
    }
    // Define existence - Purpose: True for an object or a non-empty folder
    fn storage_adapter_exists(&self, location: &str) -> bool {
        // Parse the location - Purpose: Learn the platform
        let Ok(parsed) = location_parse(location) else { return false };
        // Conditional block: local paths use the local adapter - Purpose: Unchanged behavior
        if parsed.platform == LocationPlatform::Local { return self.local.storage_adapter_exists(location); }
        // Open the store - Purpose: Failure means it does not exist for this caller
        let Ok(store) = self.cloud_storage_store(&parsed) else { return false };
        // Conditional block: a head request succeeds for an object - Purpose: The cheap check first
        if let Ok(path) = CloudStorage::cloud_storage_object_path(&parsed, location) && self.runtime.block_on(store.head(&path)).is_ok() { return true; }
        // Check for a folder - Purpose: A prefix with objects below it exists as well
        self.cloud_storage_list_keys(&store, &parsed).map(|keys| !keys.is_empty()).unwrap_or(false)
    }
    // Define size - Purpose: Ask the store for the size without reading the object
    fn storage_adapter_size(&self, location: &str) -> Option<u64> {
        // Parse the location - Purpose: Learn the platform
        let parsed = location_parse(location).ok()?;
        // Conditional block: local and unknown stores say nothing - Purpose: The core then checks the bytes it read
        if parsed.platform == LocationPlatform::Local { return None; }
        // Open the store and the path - Purpose: Prepare the request
        let (store, path) = (self.cloud_storage_store(&parsed).ok()?, CloudStorage::cloud_storage_object_path(&parsed, location).ok()?);
        // Ask for the metadata only - Purpose: No object bytes are fetched
        self.runtime.block_on(store.head(&path)).ok().map(|meta| meta.size)
    }
}
