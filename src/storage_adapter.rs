// Import the error helpers - Purpose: Report unreadable locations
use crate::error_model::{error_model_location, Outcome};
// Import the location parser - Purpose: Refuse cloud addresses honestly
use crate::location::{location_is_ignored, location_parse, LocationPlatform};
// Import interior mutability and maps - Purpose: The fake records its calls
use std::cell::RefCell;
// Import BTreeMap from std - Purpose: Make the named items usable in this file
use std::collections::BTreeMap;

// Define the trait called StorageAdapter - Purpose: The only door through which the core touches stored files
pub trait StorageAdapter {
    // Declare reading a file - Purpose: Fetch the bytes of one location
    fn storage_adapter_read_bytes(&self, location: &str) -> Outcome<Vec<u8>>;
    // Declare writing a file - Purpose: Store bytes at one location
    fn storage_adapter_write_bytes(&self, location: &str, bytes: &[u8]) -> Outcome<()>;
    // Declare listing a folder - Purpose: Find every file under a root, skipping ignored paths
    fn storage_adapter_list(&self, root: &str, ignore_patterns: &[String]) -> Outcome<Vec<String>>;
    // Declare testing existence - Purpose: Check a location without reading it
    fn storage_adapter_exists(&self, location: &str) -> bool;
    // Declare asking for a size - Purpose: Let the core refuse a huge object before its bytes are fetched, and say nothing when the store cannot tell
    fn storage_adapter_size(&self, _location: &str) -> Option<u64> {
        // Return no size by default - Purpose: Adapters that cannot ask cheaply leave the check to the bytes
        None
    }
}

// Define the structure called LocalStorage - Purpose: The always-built open source implementation on the local filesystem
pub struct LocalStorage;

// Define a function called storage_adapter_require_local with a location - Purpose: Refuse cloud addresses because the plain local adapter has no cloud part
fn storage_adapter_require_local(location: &str) -> Outcome<String> {
    // Parse the location - Purpose: Learn its platform
    let parsed = location_parse(location)?;
    // Conditional block: cloud platforms need the cloud adapter - Purpose: Stop with exit code three and a clear message instead of guessing
    if parsed.platform != LocationPlatform::Local { return Err(error_model_location(&format!("the location {location} needs a cloud adapter, and no cloud adapter is built into this program; rebuild with the feature google_cloud, amazon_web_services or microsoft_azure"))); }
    // Return the local path - Purpose: Hand it to the caller
    Ok(parsed.path)
}

// Define a function called storage_adapter_walk with a root, a folder and the ignore list - Purpose: Collect files recursively in sorted order
fn storage_adapter_walk(root: &str, folder: &str, ignore_patterns: &[String], found: &mut Vec<String>) -> Outcome<()> {
    // Read the folder - Purpose: List its entries
    let entries = std::fs::read_dir(folder).map_err(|error| error_model_location(&format!("cannot read folder {folder}: {error}")))?;
    // Collect and sort entry names - Purpose: Directory order differs between machines
    let mut names: Vec<String> = entries.filter_map(|entry| entry.ok()).map(|entry| entry.file_name().to_string_lossy().to_string()).collect();
    // Sort the names - Purpose: Deterministic order
    names.sort();
    // Loop block: for each name, classify it - Purpose: Files are listed, folders are entered, links are never followed
    for name in names {
        // Build the path - Purpose: Join folder and name with a slash
        let path = format!("{}/{}", folder.trim_end_matches('/'), name);
        // Compute the path relative to the root - Purpose: Ignore patterns apply to relative paths
        let relative = path.strip_prefix(root.trim_end_matches('/')).unwrap_or(&path).trim_start_matches('/').to_string();
        // Skip ignored paths - Purpose: Respect the ignore patterns
        if location_is_ignored(&relative, ignore_patterns) { continue; }
        // Read the file type without following links - Purpose: A symbolic link that leaves the root is never followed
        let Ok(kind) = std::fs::symlink_metadata(&path).map(|metadata| metadata.file_type()) else { continue };
        // Conditional block: folders are entered, plain files are listed - Purpose: Links are skipped
        if kind.is_dir() { storage_adapter_walk(root, &path, ignore_patterns, found)?; } else if kind.is_file() { found.push(path); }
    }
    // Return success - Purpose: The walk finished
    Ok(())
}

// Implement the adapter for the local filesystem - Purpose: Make local files readable by the core
impl StorageAdapter for LocalStorage {
    // Define reading - Purpose: Read the whole file
    fn storage_adapter_read_bytes(&self, location: &str) -> Outcome<Vec<u8>> {
        // Require a local path - Purpose: This adapter has no cloud part
        let path = storage_adapter_require_local(location)?;
        // Read the bytes - Purpose: Map failures to exit code three
        std::fs::read(&path).map_err(|error| error_model_location(&format!("cannot read {location}: {error}")))
    }
    // Define writing - Purpose: Write the whole file
    fn storage_adapter_write_bytes(&self, location: &str, bytes: &[u8]) -> Outcome<()> {
        // Require a local path - Purpose: This adapter has no cloud part
        let path = storage_adapter_require_local(location)?;
        // Write the bytes - Purpose: Map failures to exit code three
        std::fs::write(&path, bytes).map_err(|error| error_model_location(&format!("cannot write {location}: {error}")))
    }
    // Define listing - Purpose: List files under a root
    fn storage_adapter_list(&self, root: &str, ignore_patterns: &[String]) -> Outcome<Vec<String>> {
        // Require a local path - Purpose: This adapter has no cloud part
        let path = storage_adapter_require_local(root)?;
        // Create the result list - Purpose: Collect files
        let mut found = Vec::new();
        // Walk the folder - Purpose: Fill the list
        storage_adapter_walk(&path, &path, ignore_patterns, &mut found)?;
        // Return the list - Purpose: Hand it to the caller
        Ok(found)
    }
    // Define existence - Purpose: Check a path
    fn storage_adapter_exists(&self, location: &str) -> bool {
        // Return true when the local path exists - Purpose: Cloud addresses never exist here
        storage_adapter_require_local(location).map(|path| std::path::Path::new(&path).exists()).unwrap_or(false)
    }
}

// Apply the attribute below to the next item - Purpose: Control how the compiler treats it
#[derive(Default)]
// Define the structure called MemoryStorage - Purpose: A fake in-memory adapter that tests use to isolate the core from real storage
pub struct MemoryStorage {
    // Field holding the files - Purpose: Location to bytes
    pub files: RefCell<BTreeMap<String, Vec<u8>>>,
    // Field holding the recorded calls - Purpose: Let London style tests check the conversation
    pub calls: RefCell<Vec<String>>,
}

// Implement the adapter for memory - Purpose: Let tests run without a disk
impl StorageAdapter for MemoryStorage {
    // Define reading - Purpose: Record the call and return the bytes
    fn storage_adapter_read_bytes(&self, location: &str) -> Outcome<Vec<u8>> {
        // Record the call - Purpose: Tests check which locations were asked for
        self.calls.borrow_mut().push(format!("read {location}"));
        // Return the bytes or an error - Purpose: Missing files give a location error
        self.files.borrow().get(location).cloned().ok_or_else(|| error_model_location(&format!("cannot read {location}")))
    }
    // Define writing - Purpose: Record the call and store the bytes
    fn storage_adapter_write_bytes(&self, location: &str, bytes: &[u8]) -> Outcome<()> {
        // Record the call - Purpose: Tests check what was written
        self.calls.borrow_mut().push(format!("write {location}"));
        // Store the bytes - Purpose: Later reads see them
        self.files.borrow_mut().insert(location.to_string(), bytes.to_vec());
        // Return success - Purpose: Writing cannot fail in memory
        Ok(())
    }
    // Define listing - Purpose: Record the call and list matching locations
    fn storage_adapter_list(&self, root: &str, ignore_patterns: &[String]) -> Outcome<Vec<String>> {
        // Record the call - Purpose: Tests check the listing request
        self.calls.borrow_mut().push(format!("list {root}"));
        // Collect the sorted locations under the root that are not ignored - Purpose: Mimic the local walk
        let found: Vec<String> = self.files.borrow().keys().filter(|key| key.starts_with(&format!("{}/", root.trim_end_matches('/'))) && !location_is_ignored(key.strip_prefix(root).unwrap_or(key).trim_start_matches('/'), ignore_patterns)).cloned().collect();
        // Conditional block: a root with no files below it is not a folder - Purpose: The local adapter also fails on a missing folder
        if found.is_empty() && !self.files.borrow().keys().any(|key| key.starts_with(&format!("{}/", root.trim_end_matches('/')))) { return Err(error_model_location(&format!("cannot read folder {root}"))); }
        // Return the list - Purpose: Hand it to the caller
        Ok(found)
    }
    // Define existence - Purpose: Record the call and check the map
    fn storage_adapter_exists(&self, location: &str) -> bool {
        // Record the call - Purpose: Tests check the request
        self.calls.borrow_mut().push(format!("exists {location}"));
        // Return whether the file exists - Purpose: Simple lookup
        self.files.borrow().contains_key(location)
    }
}
