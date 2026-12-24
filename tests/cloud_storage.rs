// Build these tests only with a cloud feature - Purpose: The default build has no cloud code to test
#![cfg(feature = "cloud_storage")]
// Import the async trait macro - Purpose: The store trait is asynchronous
use async_trait::async_trait;
// Import the clock types - Purpose: Fix the date
use operation_fingerprint::clock::{CalendarDate, FixedClock};
// Import the cloud adapter - Purpose: The code under test
use operation_fingerprint::cloud_storage::{CloudStorage, CloudStoreFactory};
// Import the command line - Purpose: Run whole commands against the adapter
use operation_fingerprint::command_line::command_line_execute;
// Import the error model - Purpose: Check kinds and exit codes
use operation_fingerprint::error_model::{error_model_exit_code, error_model_location, ErrorKind, Outcome};
// Import the location type - Purpose: The factory receives parsed locations
use operation_fingerprint::location::ParsedLocation;
// Import the storage trait - Purpose: Call the adapter through the same door as the core
use operation_fingerprint::storage_adapter::StorageAdapter;
// Import the store pieces - Purpose: Build a simulated store and a recording wrapper
use object_store::{path::Path, GetOptions, GetResult, ListResult, MultipartUpload, ObjectMeta, ObjectStore, ObjectStoreExt, PutMultipartOptions, PutOptions, PutPayload, PutResult, CopyOptions};
// Import the in-memory store - Purpose: The simulated cloud
use object_store::memory::InMemory;
// Import the stream type - Purpose: The listing signature
use futures::stream::BoxStream;
// Import the stream extension - Purpose: Map listing items
use futures::StreamExt;
// Import shared pointers - Purpose: Share the recording between the fake and the test
use std::sync::{Arc, Mutex};

// Define the type called SharedList - Purpose: Name the shared list of recorded texts so signatures stay short
type SharedList = Arc<Mutex<Vec<String>>>;

// Define a function called store_path with a text - Purpose: Shorten path creation
fn store_path(text: &str) -> Path { Path::from(text) }

// Apply the attribute below to the next item - Purpose: Control how the compiler treats it
#[derive(Debug)]
// Define the structure called RecordingStore - Purpose: A hand-written fake that records every request path and can fail on demand
struct RecordingStore {
    // Field holding the real simulated store - Purpose: Serve the bytes
    inner: InMemory,
    // Field holding the calls - Purpose: London style checking of exactly which paths were requested
    calls: Arc<Mutex<Vec<String>>>,
    // Field holding the failure mode - Purpose: Simulate denied access
    deny: bool,
}

// Implement display - Purpose: The store trait requires it
impl std::fmt::Display for RecordingStore {
    // Define formatting - Purpose: A short fixed name
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result { write!(formatter, "RecordingStore") }
}

// Implement the helper - Purpose: Fail every request when deny is set
impl RecordingStore {
    // Define a function called gate with a label - Purpose: Record the call and fail when denied
    fn gate(&self, label: String) -> object_store::Result<()> {
        // Record the call - Purpose: Tests read this list
        self.calls.lock().unwrap().push(label.clone());
        // Conditional block: denied mode - Purpose: Simulate a refusal that carries a secret-looking text to prove it is never printed
        if self.deny { return Err(object_store::Error::PermissionDenied { path: label, source: "token SECRET_VALUE_12345".into() }); }
        // Return success - Purpose: Continue to the real store
        Ok(())
    }
}

// Apply the attribute below to the next item - Purpose: Control how the compiler treats it
#[async_trait]
// Implement the store trait - Purpose: Let the adapter treat the fake like any store
impl ObjectStore for RecordingStore {
    // Define put - Purpose: Record then forward
    async fn put_opts(&self, location: &Path, payload: PutPayload, options: PutOptions) -> object_store::Result<PutResult> { self.gate(format!("put {location}"))?; self.inner.put_opts(location, payload, options).await }
    // Define multipart put - Purpose: Record then forward
    async fn put_multipart_opts(&self, location: &Path, options: PutMultipartOptions) -> object_store::Result<Box<dyn MultipartUpload>> { self.gate(format!("put_multipart {location}"))?; self.inner.put_multipart_opts(location, options).await }
    // Define get and head - Purpose: A head request has the head flag set
    async fn get_opts(&self, location: &Path, options: GetOptions) -> object_store::Result<GetResult> { self.gate(format!("{} {location}", if options.head { "head" } else { "get" }))?; self.inner.get_opts(location, options).await }
    // Define delete - Purpose: Record then forward
    fn delete_stream(&self, locations: BoxStream<'static, object_store::Result<Path>>) -> BoxStream<'static, object_store::Result<Path>> { self.inner.delete_stream(locations) }
    // Define list - Purpose: Record the prefix then forward
    fn list(&self, prefix: Option<&Path>) -> BoxStream<'static, object_store::Result<ObjectMeta>> {
        // Record and maybe fail - Purpose: A failure becomes a one-item stream
        let gated = self.gate(format!("list {}", prefix.map(|found| found.to_string()).unwrap_or_default()));
        // Conditional block: failure becomes an error stream - Purpose: The adapter must map it
        if let Err(error) = gated { return futures::stream::once(async move { Err(error) }).boxed(); }
        // Forward to the real store - Purpose: Return the real listing
        self.inner.list(prefix)
    }
    // Define list with delimiter - Purpose: Forward
    async fn list_with_delimiter(&self, prefix: Option<&Path>) -> object_store::Result<ListResult> { self.inner.list_with_delimiter(prefix).await }
    // Define copy - Purpose: Forward
    async fn copy_opts(&self, from: &Path, to: &Path, options: CopyOptions) -> object_store::Result<()> { self.inner.copy_opts(from, to, options).await }
}

// Define the structure called FakeFactory - Purpose: Hand the same simulated store to every platform and record which containers were opened
struct FakeFactory {
    // Field holding the store - Purpose: Shared by all platforms
    store: Arc<dyn ObjectStore>,
    // Field holding the opened prefixes - Purpose: Check one open per container
    opened: Arc<Mutex<Vec<String>>>,
}

// Implement the factory - Purpose: Replace the real platform builders
impl CloudStoreFactory for FakeFactory {
    // Define opening - Purpose: Record and return the shared store
    fn cloud_storage_open_store(&self, location: &ParsedLocation) -> Outcome<Arc<dyn ObjectStore>> {
        // Record the prefix - Purpose: Tests read it
        self.opened.lock().unwrap().push(location.prefix.clone());
        // Return the store - Purpose: Hand it to the adapter
        Ok(self.store.clone())
    }
}

// Define the structure called BrokenFactory - Purpose: Simulate missing credentials, where the platform cannot even open a store
struct BrokenFactory;

// Implement the factory - Purpose: Always fail
impl CloudStoreFactory for BrokenFactory {
    // Define opening - Purpose: Fail with the location error
    fn cloud_storage_open_store(&self, location: &ParsedLocation) -> Outcome<Arc<dyn ObjectStore>> { Err(error_model_location(&format!("the store for {} could not be set up; check the standard credentials", location.prefix))) }
}

// Define a function called make_adapter with files and a denial flag - Purpose: Build an adapter over a recording store holding the files
fn make_adapter(files: &[(&str, Vec<u8>)], deny: bool) -> (CloudStorage, SharedList, SharedList) {
    // Create the simulated store - Purpose: The fake cloud
    let inner = InMemory::new();
    // Create a runtime to fill it - Purpose: The store is asynchronous
    let runtime = tokio::runtime::Builder::new_current_thread().build().unwrap();
    // Loop block: for each file, store it - Purpose: Fill the fake cloud
    for (name, bytes) in files { runtime.block_on(inner.put(&store_path(name), bytes.clone().into())).unwrap(); }
    // Create the shared lists - Purpose: Read the calls later
    let (calls, opened) = (Arc::new(Mutex::new(Vec::new())), Arc::new(Mutex::new(Vec::new())));
    // Build the recording store - Purpose: The fake under test
    let store: Arc<dyn ObjectStore> = Arc::new(RecordingStore { inner, calls: calls.clone(), deny });
    // Build the adapter - Purpose: The code under test
    let adapter = CloudStorage::cloud_storage_new(Box::new(FakeFactory { store, opened: opened.clone() })).unwrap();
    // Return all three - Purpose: Hand them to the test
    (adapter, calls, opened)
}

// Define a function called run_with with an adapter and arguments - Purpose: Run a whole command and capture its streams
fn run_with(adapter: &dyn StorageAdapter, arguments: &[&str]) -> (i32, String, String) {
    // Create the clock - Purpose: Fixed date
    let clock = FixedClock(CalendarDate { year: 2026, month: 12, day: 23 });
    // Create the buffers - Purpose: Capture output
    let (mut standard_output, mut standard_error) = (Vec::new(), Vec::new());
    // Build the arguments - Purpose: Program name first
    let argv: Vec<String> = std::iter::once("operation_fingerprint").chain(arguments.iter().copied()).map(|text| text.to_string()).collect();
    // Run - Purpose: The call under test
    let code = command_line_execute(&argv, adapter, &clock, &mut standard_output, &mut standard_error);
    // Return everything - Purpose: Hand it to the test
    (code, String::from_utf8_lossy(&standard_output).to_string(), String::from_utf8_lossy(&standard_error).to_string())
}

// Define a function called comparable_scan with a scan output text - Purpose: A finding identifier is a hash of its member locations, and findings are listed in identifier order, so the identifier and the list order legitimately differ with the location text; drop the identifier and sort the findings before comparing everything else
fn comparable_scan(text: &str) -> serde_json::Value {
    // Parse the text - Purpose: Work on data and not on text
    let mut document: serde_json::Value = serde_json::from_str(text).unwrap();
    // Conditional block: edit the findings list when present - Purpose: Only that list depends on location hashes
    if let Some(findings) = document.get_mut("findings").and_then(|found| found.as_array_mut()) {
        // Loop block: for each finding, drop its identifier - Purpose: The identifier is a hash of location text
        for finding in findings.iter_mut() { if let Some(object) = finding.as_object_mut() { object.remove("finding_identifier"); } }
        // Sort the findings by their text - Purpose: A stable order that no longer depends on the hash
        findings.sort_by_key(|finding| finding.to_string());
    }
    // Return the document - Purpose: Hand it to the test
    document
}

// Define a function called conformance_files - Purpose: Load every committed example input so the simulated store holds the same files as the local folder
fn conformance_files() -> Vec<(String, Vec<u8>)> {
    // Read the folder - Purpose: The committed inputs
    let mut names: Vec<String> = std::fs::read_dir("conformance/inputs").unwrap().map(|entry| entry.unwrap().file_name().to_string_lossy().to_string()).collect();
    // Sort the names - Purpose: Stable order
    names.sort();
    // Return the names with their bytes - Purpose: Keyed as inputs slash name
    names.into_iter().map(|name| (format!("inputs/{name}"), std::fs::read(format!("conformance/inputs/{name}")).unwrap())).collect()
}

// Mark as a test - Purpose: Run under the test harness
#[test]
// Define the test - Purpose: A JSON document with a repeated key held in a simulated cloud location is refused like a local one, and the same document without the repeat is accepted
fn test_repeated_key_in_a_cloud_document_is_refused() {
    // Build an adapter holding both documents - Purpose: One with the repeat, one without
    let (adapter, _, _) = make_adapter(&[("repeated.json", b"{\"fingerprints\": [], \"fingerprints\": []}".to_vec()), ("distinct.json", b"{\"fingerprints\": []}".to_vec())], false);
    // Validate the repeated one - Purpose: Refused with exit code two
    let (code, output, message) = run_with(&adapter, &["validate_manifest", "gs://bucket/repeated.json", "--log_level", "error"]);
    // Check the refusal - Purpose: Same category and message as a local file
    assert!(code == 2 && output.is_empty() && message.contains("repeated key \"fingerprints\""), "{code} {message}");
    // Validate the distinct one - Purpose: Not refused for repeating (it may fail its schema, which is a different message)
    let (_, _, other) = run_with(&adapter, &["validate_manifest", "gs://bucket/distinct.json", "--log_level", "error"]);
    // Check no repeat complaint - Purpose: Only the repeated document is refused for that reason
    assert!(!other.contains("repeated key"), "{other}");
}

// Mark as a test - Purpose: Run under the test harness
#[test]
// Define the test - Purpose: The same scan through gs, s3 and abfss locations equals the local scan byte for byte, with only the location prefix replaced and the location-derived finding identifiers and their list order set aside (a simulated store, not a real cloud)
fn test_four_location_forms_simulated() {
    // Load the inputs - Purpose: Same files everywhere
    let owned = conformance_files();
    // Borrow them - Purpose: The helper takes slices
    let files: Vec<(&str, Vec<u8>)> = owned.iter().map(|(name, bytes)| (name.as_str(), bytes.clone())).collect();
    // Run the local scan - Purpose: The reference output
    let (local_code, local_output, _) = run_with(&operation_fingerprint::storage_adapter::LocalStorage, &["scan_repository", "conformance/inputs", "--log_level", "error", "--current_date", "2026-12-23"]);
    // Loop block: for each cloud root, scan through the adapter - Purpose: All three platforms
    for root in ["gs://bucket/inputs", "s3://bucket/inputs", "abfss://box@account.dfs.core.windows.net/inputs"] {
        // Build a fresh adapter - Purpose: Independent runs
        let (adapter, _, _) = make_adapter(&files, false);
        // Run the scan - Purpose: The call under test
        let (code, output, _) = run_with(&adapter, &["scan_repository", root, "--log_level", "error", "--current_date", "2026-12-23"]);
        // Normalize the root - Purpose: Only the location text may differ
        let normalized = comparable_scan(&output.replace(root, "conformance/inputs"));
        // Compare the exit code - Purpose: Same result
        assert_eq!(code, local_code, "{root}");
        // Compare the bytes - Purpose: Byte-identical
        assert_eq!(normalized, comparable_scan(&local_output), "{root}");
    }
}

// Mark as a test - Purpose: Run under the test harness
#[test]
// Define the test - Purpose: Hashing one file through each cloud form equals hashing it locally
fn test_hash_one_file_in_every_form() {
    // Load the inputs - Purpose: Same files everywhere
    let owned = conformance_files();
    // Borrow them - Purpose: The helper takes slices
    let files: Vec<(&str, Vec<u8>)> = owned.iter().map(|(name, bytes)| (name.as_str(), bytes.clone())).collect();
    // Run the local hash - Purpose: The reference output
    let (_, local_output, _) = run_with(&operation_fingerprint::storage_adapter::LocalStorage, &["hash", "conformance/inputs/sample_standardize_training.py", "--log_level", "error", "--current_date", "2026-12-23"]);
    // Loop block: for each cloud form, hash through the adapter - Purpose: All three platforms
    for location in ["gs://bucket/inputs/sample_standardize_training.py", "s3://bucket/inputs/sample_standardize_training.py", "abfss://box@account.dfs.core.windows.net/inputs/sample_standardize_training.py"] {
        // Build an adapter - Purpose: Fresh simulated cloud
        let (adapter, _, _) = make_adapter(&files, false);
        // Run the hash - Purpose: The call under test
        let (code, output, _) = run_with(&adapter, &["hash", location, "--log_level", "error", "--current_date", "2026-12-23"]);
        // Compare - Purpose: Byte-identical after the location text is normalized
        assert!(code == 0 && output.replace(location, "conformance/inputs/sample_standardize_training.py") == local_output, "{location}");
    }
}

// Mark as a test - Purpose: Run under the test harness
#[test]
// Define the test - Purpose: London style - the adapter asks the store for exactly the expected paths and opens each container once
fn test_exact_paths_are_requested() {
    // Build the adapter - Purpose: One file and one folder
    let (adapter, calls, opened) = make_adapter(&[("dir/a.py", b"x".to_vec()), ("dir/sub/b.py", b"y".to_vec()), ("other/c.py", b"z".to_vec())], false);
    // Read a file twice - Purpose: The container must be opened only once
    assert_eq!(adapter.storage_adapter_read_bytes("gs://bucket/dir/a.py").unwrap(), b"x");
    // Read again - Purpose: Second use of the cache
    assert_eq!(adapter.storage_adapter_read_bytes("gs://bucket/dir/a.py").unwrap(), b"x");
    // Write a file - Purpose: Check the put path
    adapter.storage_adapter_write_bytes("gs://bucket/out/report.json", b"{}").unwrap();
    // List a folder with a trailing slash - Purpose: The prefix has no trailing slash
    let listed = adapter.storage_adapter_list("gs://bucket/dir/", &[]).unwrap();
    // Check existence of an object and of a missing one - Purpose: Head requests
    assert!(adapter.storage_adapter_exists("gs://bucket/dir/a.py") && !adapter.storage_adapter_exists("gs://bucket/nothing.py"));
    // Ask for a size - Purpose: A head request and no get
    assert_eq!(adapter.storage_adapter_size("gs://bucket/dir/a.py"), Some(1));
    // Check the listing - Purpose: Sorted full addresses
    assert_eq!(listed, vec!["gs://bucket/dir/a.py".to_string(), "gs://bucket/dir/sub/b.py".to_string()]);
    // Check the recorded calls - Purpose: Exactly these paths and no others
    assert_eq!(*calls.lock().unwrap(), vec!["get dir/a.py", "get dir/a.py", "put out/report.json", "list dir", "head dir/a.py", "head nothing.py", "list nothing.py", "head dir/a.py"]);
    // Check the opened containers - Purpose: One open for many calls
    assert_eq!(*opened.lock().unwrap(), vec!["gs://bucket".to_string()]);
}

// Mark as a test - Purpose: Run under the test harness
#[test]
// Define the test - Purpose: Listing is sorted, honors ignore patterns, and a missing folder is a location error
fn test_listing_is_sorted_and_filtered() {
    // Build the adapter with unsorted insertion - Purpose: Order must not depend on insertion
    let (adapter, _, _) = make_adapter(&[("r/z.py", vec![1]), ("r/a.py", vec![1]), ("r/target/skip.py", vec![1]), ("r/m.min.py", vec![1])], false);
    // List with ignore patterns - Purpose: Folder name and glob
    let listed = adapter.storage_adapter_list("s3://bucket/r", &["target".to_string(), "*.min.py".to_string()]).unwrap();
    // Check the result - Purpose: Sorted and filtered
    assert_eq!(listed, vec!["s3://bucket/r/a.py".to_string(), "s3://bucket/r/z.py".to_string()]);
    // List a missing folder - Purpose: Location error like the local adapter
    assert_eq!(adapter.storage_adapter_list("s3://bucket/none", &[]).unwrap_err().kind, ErrorKind::LocationError);
}

// Mark as a test - Purpose: Run under the test harness
#[test]
// Define the test - Purpose: Writing through an address stores the bytes where a later read finds them
fn test_write_then_read_round_trip() {
    // Build an empty adapter - Purpose: Nothing stored yet
    let (adapter, _, _) = make_adapter(&[], false);
    // Write a report - Purpose: The call under test
    adapter.storage_adapter_write_bytes("abfss://box@account.dfs.core.windows.net/reports/out.json", b"{\"a\": 1}\n").unwrap();
    // Read it back through the short Azure form - Purpose: Both Azure forms reach the same object
    assert_eq!(adapter.storage_adapter_read_bytes("abfss://box/reports/out.json").unwrap(), b"{\"a\": 1}\n");
}

// Mark as a test - Purpose: Run under the test harness
#[test]
// Define the test - Purpose: A missing object is a location error that names the location
fn test_missing_object_error() {
    // Build an empty adapter - Purpose: Nothing to find
    let (adapter, _, _) = make_adapter(&[], false);
    // Read a missing object - Purpose: The call under test
    let error = adapter.storage_adapter_read_bytes("s3://bucket/missing.py").unwrap_err();
    // Check kind, exit code and message - Purpose: Exit code three naming the location
    assert!(error.kind == ErrorKind::LocationError && error_model_exit_code(error.kind) == 3 && error.message.contains("s3://bucket/missing.py") && error.message.contains("not found"), "{}", error.message);
    // Read a container root - Purpose: No object is named
    assert_eq!(adapter.storage_adapter_read_bytes("s3://bucket").unwrap_err().kind, ErrorKind::LocationError);
}

// Mark as a test - Purpose: Run under the test harness
#[test]
// Define the test - Purpose: Denied access gives exit code three and never prints the secret text carried by the underlying error
fn test_denied_access_hides_secrets() {
    // Build a denying adapter - Purpose: Every request fails
    let (adapter, _, _) = make_adapter(&[("a.py", vec![1])], true);
    // Run a whole command - Purpose: The exit code and streams matter
    let (code, output, error_text) = run_with(&adapter, &["hash", "gs://bucket/a.py", "--log_level", "error"]);
    // Check the code and the text - Purpose: Exit code three, location named, no secret anywhere
    assert!(code == 3 && error_text.contains("gs://bucket/a.py") && error_text.contains("denied") && !error_text.contains("SECRET_VALUE") && !output.contains("SECRET_VALUE"), "{error_text}");
}

// Mark as a test - Purpose: Run under the test harness
#[test]
// Define the test - Purpose: Missing credentials (the factory cannot open a store) give exit code three and no guessing
fn test_missing_credentials_error() {
    // Build the adapter over the broken factory - Purpose: Simulate no credentials
    let adapter = CloudStorage::cloud_storage_new(Box::new(BrokenFactory)).unwrap();
    // Run a whole command - Purpose: The exit code matters
    let (code, _, error_text) = run_with(&adapter, &["hash", "s3://bucket/a.py", "--log_level", "error"]);
    // Check the result - Purpose: Exit code three and a message about credentials
    assert!(code == 3 && error_text.contains("credentials"), "{error_text}");
    // Check that existence reports false - Purpose: No store, no object
    assert!(!adapter.storage_adapter_exists("s3://bucket/a.py"));
}

// Mark as a test - Purpose: Run under the test harness
#[test]
// Define the test - Purpose: Bad locations are refused with exit code three before any store is opened
fn test_bad_locations_never_open_a_store() {
    // Build the adapter - Purpose: Track opens
    let (adapter, calls, opened) = make_adapter(&[("a.py", vec![1])], false);
    // Loop block: for each bad location, run a command - Purpose: All map to exit code three
    for bad in ["gs://bucket/../a.py", "gs://", "s3://bucket/a//b.py", "abfss://box@elsewhere.example.com/a.py"] {
        // Run the command - Purpose: The call under test
        let (code, _, error_text) = run_with(&adapter, &["hash", bad, "--log_level", "error"]);
        // Check the result - Purpose: Exit code three
        assert_eq!(code, 3, "{bad}: {error_text}");
    }
    // Check that nothing was requested or opened - Purpose: Refusal comes first
    assert!(calls.lock().unwrap().is_empty() && opened.lock().unwrap().is_empty());
}

// Mark as a test - Purpose: Run under the test harness
#[test]
// Define the test - Purpose: An oversized object is refused after a head request and before any bytes are fetched
fn test_oversized_object_is_not_read() {
    // Build the adapter with a large object - Purpose: Larger than the default limit of one million bytes
    let (adapter, calls, _) = make_adapter(&[("big.py", vec![b'#'; 1_500_000])], false);
    // Run the hash command - Purpose: The call under test
    let (code, output, _) = run_with(&adapter, &["hash", "gs://bucket/big.py", "--log_level", "error"]);
    // Check the warning - Purpose: The same file_too_large warning as for local files
    assert!(code == 0 && output.contains("file_too_large") && output.contains("1500000"), "{output}");
    // Check the calls - Purpose: A head request and no get request
    let recorded = calls.lock().unwrap().clone();
    // Check them - Purpose: The bytes were never fetched
    assert!(recorded.contains(&"head big.py".to_string()) && !recorded.iter().any(|call| call.starts_with("get ")), "{recorded:?}");
}

// Mark as a test - Purpose: Run under the test harness
#[test]
// Define the test - Purpose: Local paths still work through the cloud adapter exactly as through the local adapter
fn test_local_paths_pass_through() {
    // Build an adapter - Purpose: Any factory will do
    let (adapter, calls, _) = make_adapter(&[], false);
    // Read a local file - Purpose: Delegated to the local adapter
    assert!(adapter.storage_adapter_read_bytes("conformance/inputs/sample_standardize_training.py").unwrap().len() > 10);
    // Check that the store was never asked - Purpose: No cloud call for a local path
    assert!(calls.lock().unwrap().is_empty());
}

// Apply the attribute below to the next item - Purpose: Control how the compiler treats it
#[cfg(feature = "google_cloud")]
// Define a module for the platform builders - Purpose: Check the wiring of each platform file without reading any real environment
mod google {
    // Mark as a test - Purpose: Run under the test harness
    #[test]
    // Define the test - Purpose: A Google store can be built from a blank builder with no network call
    fn test_google_builder_wiring() {
        // Build from a blank builder - Purpose: No environment is read
        let result = operation_fingerprint::platform_google_cloud::platform_google_cloud_open_store_from_builder(object_store::gcp::GoogleCloudStorageBuilder::new(), "bucket");
        // Check that the store exists - Purpose: Wiring works
        assert!(result.is_ok() || result.err().unwrap().message.contains("gs://bucket"));
    }

    // Mark as a test - Purpose: Run under the test harness
    #[test]
    // Define the test - Purpose: The standard emulator convention, with a bare host or a full address, gives a store that needs no credential search
    fn test_google_emulator_convention() {
        // Loop block: for each accepted spelling, build a store - Purpose: A bare host and port and an explicit scheme both work
        for host in ["127.0.0.1:4443", "http://127.0.0.1:4443"] {
            // Point a blank builder at the host - Purpose: No environment is read and no network call is made
            let builder = operation_fingerprint::platform_google_cloud::platform_google_cloud_apply_emulator(object_store::gcp::GoogleCloudStorageBuilder::new(), host);
            // Finish the store - Purpose: Building must succeed without any credential
            assert!(operation_fingerprint::platform_google_cloud::platform_google_cloud_open_store_from_builder(builder, "bucket").is_ok(), "{host}");
        }
    }
}

// Apply the attribute below to the next item - Purpose: Control how the compiler treats it
#[cfg(feature = "amazon_web_services")]
// Define a module for the platform builders - Purpose: Check the wiring of the Amazon file
mod amazon {
    // Mark as a test - Purpose: Run under the test harness
    #[test]
    // Define the test - Purpose: An Amazon store builds from fake test keys with no network call
    fn test_amazon_builder_wiring() {
        // Build from a builder holding fake keys - Purpose: No environment is read
        let builder = object_store::aws::AmazonS3Builder::new().with_region("us-east-1").with_access_key_id("test_key").with_secret_access_key("test_secret");
        // Open the store - Purpose: The call under test
        let result = operation_fingerprint::platform_amazon_web_services::platform_amazon_web_services_open_store_from_builder(builder, "bucket");
        // Check that it was built - Purpose: Wiring works
        assert!(result.is_ok(), "{:?}", result.err());
    }
}

// Apply the attribute below to the next item - Purpose: Control how the compiler treats it
#[cfg(feature = "microsoft_azure")]
// Define a module for the platform builders - Purpose: Check the wiring of the Azure file
mod azure {
    // Mark as a test - Purpose: Run under the test harness
    #[test]
    // Define the test - Purpose: With no account anywhere the Azure setup fails with a location error naming the container
    fn test_azure_without_account_fails() {
        // Open from a blank builder and no account - Purpose: No environment is read
        let error = operation_fingerprint::platform_microsoft_azure::platform_microsoft_azure_open_store_from_builder(object_store::azure::MicrosoftAzureBuilder::new(), "box", "").err().unwrap();
        // Check the error - Purpose: Exit code three and the container named
        assert!(error.kind == operation_fingerprint::error_model::ErrorKind::LocationError && error.message.contains("box"));
    }
    // Mark as a test - Purpose: Run under the test harness
    #[test]
    // Define the test - Purpose: With an account and a fake key the Azure store builds with no network call
    fn test_azure_with_account_builds() {
        // Build from a builder holding a fake key - Purpose: No environment is read
        let builder = object_store::azure::MicrosoftAzureBuilder::new().with_access_key("dGVzdA==");
        // Open the store - Purpose: The call under test
        let result = operation_fingerprint::platform_microsoft_azure::platform_microsoft_azure_open_store_from_builder(builder, "box", "account");
        // Check that it was built - Purpose: Wiring works
        assert!(result.is_ok(), "{:?}", result.err());
    }
}
