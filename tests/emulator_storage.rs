// Build these tests only with a cloud feature - Purpose: The default build has no cloud code to test
#![cfg(feature = "cloud_common")]
// Import the clock types - Purpose: Fix the date
use operation_fingerprint::clock::{CalendarDate, FixedClock};
// Import the cloud adapter - Purpose: The real adapter under test
use operation_fingerprint::cloud_storage::{CloudStorage, CloudStoreFactory};
// Import the command line - Purpose: Run whole commands against the adapter
use operation_fingerprint::command_line::command_line_execute;
// Import the error model - Purpose: Check kinds and exit codes
use operation_fingerprint::error_model::{error_model_exit_code, ErrorKind, Outcome};
// Import the location type - Purpose: The factory receives parsed locations
use operation_fingerprint::location::ParsedLocation;
// Import the storage trait - Purpose: Call the adapter through the same door as the core
use operation_fingerprint::storage_adapter::{LocalStorage, StorageAdapter};
// Import the store pieces - Purpose: Open stores and clean them up
use object_store::{ObjectStore, ObjectStoreExt};
// Import the stream helper - Purpose: Collect listings during cleanup
use futures::TryStreamExt;
// Import shared pointers - Purpose: Stores are shared
use std::sync::Arc;

// Define the type called StoreOpener - Purpose: Name the store opening function type so signatures stay short
type StoreOpener = fn(&str) -> Outcome<Arc<dyn ObjectStore>>;

// Define the type called Seeder - Purpose: Name the seeding function type so signatures stay short
type Seeder = fn(&str, &str, &[u8]) -> bool;

// Define the structure called Platform - Purpose: Everything that differs between the three emulators, so every check is written once
struct Platform {
    // Field holding the short name - Purpose: Part of every bucket name and message
    name: &'static str,
    // Field holding the emulator port - Purpose: Detect an emulator that is not running
    port: u16,
    // Field holding the store opener - Purpose: Build a real platform store pointed at the emulator
    open: StoreOpener,
    // Field holding the bucket creator - Purpose: Emulator buckets must exist before use
    create: fn(&str) -> bool,
    // Field holding the bucket remover - Purpose: Leave the shared emulator clean
    delete: fn(&str),
    // Field holding the address builder - Purpose: Turn a bucket and a path into the platform's address form
    address: fn(&str, &str) -> String,
    // Field holding an optional seeding method - Purpose: A look-alike that cannot accept writes through the standard store client is filled through its own interface
    seed: Option<Seeder>,
    // Field holding the environment pairs - Purpose: The standard variables that point the real program at the emulator
    environment: fn() -> Vec<(String, String)>,
}

// Define the structure called EmulatorFactory - Purpose: A store factory that opens real platform stores pointed at an emulator
struct EmulatorFactory { open: StoreOpener }

// Implement the factory - Purpose: Let the real adapter use the emulator stores
impl CloudStoreFactory for EmulatorFactory {
    // Define opening - Purpose: Open the store for the container of the location
    fn cloud_storage_open_store(&self, location: &ParsedLocation) -> Outcome<Arc<dyn ObjectStore>> { (self.open)(&location.container) }
}

// Define a function called emulator_enabled with a name - Purpose: Keep cargo test hermetic unless the person asks for the emulator tests
fn emulator_enabled(name: &str) -> bool {
    // Read the switch - Purpose: Only the value 1 turns the tests on
    let on = std::env::var("EMULATOR_TESTS").map(|value| value == "1").unwrap_or(false);
    // Conditional block: say plainly that the test was skipped - Purpose: A silent pass would hide that nothing ran
    if !on { println!("SKIPPED {name}: set EMULATOR_TESTS=1 to run against the local emulator"); }
    // Return the switch - Purpose: The test returns early when it is off
    on
}

// Define a function called http_fetch with a method, a url, headers and a body - Purpose: Send one small request to a local emulator and return the status code and the answer text
fn http_fetch(method: &str, url: &str, headers: &[String], body: &[u8]) -> (u16, String) {
    // Import the writer trait - Purpose: Feed the body to curl through its standard input so binary bytes survive
    use std::io::Write;
    // Build the arguments - Purpose: Silent, with the status code printed after the answer
    let mut arguments: Vec<String> = ["-s", "-m", "60", "-w", "\n%{http_code}", "-X", method].iter().map(|text| text.to_string()).collect();
    // Loop block: for each header, add it - Purpose: Content type and signatures
    for header in headers { arguments.push("-H".into()); arguments.push(header.clone()); }
    // Add the body source and the url - Purpose: The body comes from standard input, then the address
    arguments.extend(["--data-binary".to_string(), "@-".to_string(), url.to_string()]);
    // Start curl - Purpose: Only loopback addresses are ever passed in
    let mut child = std::process::Command::new("curl").args(&arguments).stdin(std::process::Stdio::piped()).stdout(std::process::Stdio::piped()).spawn().expect("curl must be installed to prepare the emulators");
    // Send the body - Purpose: Then close the input so curl proceeds
    child.stdin.take().unwrap().write_all(body).unwrap();
    // Wait for the answer - Purpose: Collect the text
    let output = child.wait_with_output().unwrap();
    // Split the text - Purpose: The last line is the status code
    let text = String::from_utf8_lossy(&output.stdout).to_string();
    // Find the last line break - Purpose: Separate answer and code
    let (answer, code) = text.rsplit_once('\n').unwrap_or(("", "0"));
    // Return both - Purpose: Zero means no answer at all
    (code.trim().parse().unwrap_or(0), answer.to_string())
}

// Define a function called http_call with a method, a url, headers and a body - Purpose: The same request when only the status code matters
fn http_call(method: &str, url: &str, headers: &[String], body: &[u8]) -> u16 { http_fetch(method, url, headers, body).0 }

// Define a function called google_purge with a bucket - Purpose: Empty and remove a Google look-alike bucket through its own JSON interface, because it refuses to remove a bucket that holds objects and does not accept the standard client's XML delete
fn google_purge(bucket: &str) {
    // List the objects - Purpose: Find what to delete
    let (_, listing) = http_fetch("GET", &format!("http://127.0.0.1:4443/storage/v1/b/{bucket}/o"), &[], b"");
    // Parse the listing - Purpose: The names are in a JSON array
    let document: serde_json::Value = serde_json::from_str(&listing).unwrap_or(serde_json::Value::Null);
    // Loop block: for each object, delete it - Purpose: Empty the bucket
    for item in document.get("items").and_then(|found| found.as_array()).cloned().unwrap_or_default() {
        // Read the name - Purpose: The delete address uses it
        let name = item.get("name").and_then(|found| found.as_str()).unwrap_or("").replace('/', "%2F");
        // Delete it - Purpose: One object
        http_call("DELETE", &format!("http://127.0.0.1:4443/storage/v1/b/{bucket}/o/{name}"), &[], b"");
    }
    // Remove the bucket - Purpose: Delete what this test created
    http_call("DELETE", &format!("http://127.0.0.1:4443/storage/v1/b/{bucket}"), &[], b"");
}

// Define the constant called AZURE_KEY - Purpose: The well-known public development key of the Azure Blob look-alike, published in Microsoft's documentation, never a real secret
const AZURE_KEY: &str = "Eby8vdM02xNOcqFlqUwJPLlmEtlCDXJ1OUzFT50uSRZ6IFsuFq2UVErCz4I6tq/K1SZFPTOtr/KBHBeksoGMGw==";

// Define a function called azure_signature with a text - Purpose: Sign a request with the public development key using HMAC (Hash-based Message Authentication Code) over SHA-256
fn azure_signature(text: &str) -> String {
    // Import the digest trait - Purpose: Hash bytes
    use base64::Engine;
    // Import the hash - Purpose: SHA-256 is the block of HMAC
    use sha2::{Digest, Sha256};
    // Decode the key - Purpose: The key is stored in base64
    let mut key = base64::engine::general_purpose::STANDARD.decode(AZURE_KEY).unwrap();
    // Pad the key to one block - Purpose: HMAC works on a 64-byte block
    key.resize(64, 0);
    // Build the two pads - Purpose: Inner and outer keys of HMAC
    let inner: Vec<u8> = key.iter().map(|byte| byte ^ 0x36).chain(text.bytes()).collect();
    // Hash the inner part - Purpose: First HMAC pass
    let first = Sha256::digest(&inner);
    // Build the outer part - Purpose: Second HMAC pass over the first digest
    let outer: Vec<u8> = key.iter().map(|byte| byte ^ 0x5c).chain(first.iter().copied()).collect();
    // Encode the result - Purpose: The request header carries base64
    base64::engine::general_purpose::STANDARD.encode(Sha256::digest(&outer))
}

// Define a function called azure_container_call with a method and a container - Purpose: Create or delete an Azure look-alike container with a signed request
fn azure_container_call(method: &str, container: &str) -> u16 {
    // Read the current date - Purpose: The signed text contains it
    let date = String::from_utf8(std::process::Command::new("date").args(["-u", "+%a, %d %b %Y %H:%M:%S GMT"]).output().unwrap().stdout).unwrap().trim().to_string();
    // Build the text to sign - Purpose: Eleven empty standard headers, then the date and version headers, then the resource
    let text = format!("{method}\n{}x-ms-date:{date}\nx-ms-version:2021-08-06\n/devstoreaccount1/devstoreaccount1/{container}\nrestype:container", "\n".repeat(11));
    // Build the headers - Purpose: Date, version and the signature
    let headers = [format!("x-ms-date: {date}"), "x-ms-version: 2021-08-06".to_string(), "Content-Type:".to_string(), format!("Authorization: SharedKey devstoreaccount1:{}", azure_signature(&text))];
    // Send the request - Purpose: The look-alike answers with a status code
    http_call(method, &format!("http://127.0.0.1:10000/devstoreaccount1/{container}?restype=container"), &headers, b"")
}

// Apply the attribute below to the next item - Purpose: Build this description only with its platform feature
#[cfg(feature = "google_cloud")]
// Define a function called google_platform - Purpose: Describe the Google Cloud Storage look-alike
fn google_platform() -> Platform {
    // Return the description - Purpose: Hand it to the shared checks
    Platform {
        // Name - Purpose: Bucket names
        name: "google",
        // Port - Purpose: Reachability
        port: 4443,
        // Opener - Purpose: Use the same builder helper as the real program, with the emulator convention
        open: |bucket| operation_fingerprint::platform_google_cloud::platform_google_cloud_open_store_from_builder(operation_fingerprint::platform_google_cloud::platform_google_cloud_apply_emulator(object_store::gcp::GoogleCloudStorageBuilder::new(), "127.0.0.1:4443"), bucket),
        // Creator - Purpose: The look-alike has a JSON interface for buckets
        create: |bucket| http_call("POST", "http://127.0.0.1:4443/storage/v1/b", &["content-type: application/json".to_string()], format!("{{\"name\":\"{bucket}\"}}").as_bytes()) == 200,
        // Remover - Purpose: Clean up
        delete: google_purge,
        // Address - Purpose: gs form
        address: |bucket, path| format!("gs://{bucket}/{path}"),
        // Seeding - Purpose: fake-gcs-server 1.56.1 refuses the XML upload used by the store client, so objects are put through its JSON upload interface
        seed: Some(|bucket, path, bytes| http_call("POST", &format!("http://127.0.0.1:4443/upload/storage/v1/b/{bucket}/o?uploadType=media&name={}", path.replace('/', "%2F")), &["content-type: application/octet-stream".to_string()], bytes) == 200),
        // Environment - Purpose: The standard emulator variable and nothing else
        environment: || vec![("STORAGE_EMULATOR_HOST".to_string(), "127.0.0.1:4443".to_string())],
    }
}

// Apply the attribute below to the next item - Purpose: Build this description only with its platform feature
#[cfg(feature = "amazon_web_services")]
// Define a function called amazon_platform - Purpose: Describe the Amazon S3 look-alike
fn amazon_platform() -> Platform {
    // Return the description - Purpose: Hand it to the shared checks
    Platform {
        // Name - Purpose: Bucket names
        name: "amazon",
        // Port - Purpose: Reachability
        port: 5001,
        // Opener - Purpose: Dummy keys, plain http and path-style addressing, which is the default
        open: |bucket| operation_fingerprint::platform_amazon_web_services::platform_amazon_web_services_open_store_from_builder(object_store::aws::AmazonS3Builder::new().with_endpoint("http://127.0.0.1:5001").with_allow_http(true).with_region("us-east-1").with_access_key_id("dummy").with_secret_access_key("dummy"), bucket),
        // Creator - Purpose: S3 bucket creation is a plain put
        create: |bucket| http_call("PUT", &format!("http://127.0.0.1:5001/{bucket}"), &[], b"") == 200,
        // Remover - Purpose: Clean up
        delete: |bucket| { http_call("DELETE", &format!("http://127.0.0.1:5001/{bucket}"), &[], b""); },
        // Address - Purpose: s3 form
        address: |bucket, path| format!("s3://{bucket}/{path}"),
        // Seeding - Purpose: The store client writes directly
        seed: None,
        // Environment - Purpose: The standard variables, with dummy keys
        environment: || [("AWS_ENDPOINT", "http://127.0.0.1:5001"), ("AWS_ALLOW_HTTP", "true"), ("AWS_REGION", "us-east-1"), ("AWS_ACCESS_KEY_ID", "dummy"), ("AWS_SECRET_ACCESS_KEY", "dummy")].iter().map(|(key, value)| (key.to_string(), value.to_string())).collect(),
    }
}

// Apply the attribute below to the next item - Purpose: Build this description only with its platform feature
#[cfg(feature = "microsoft_azure")]
// Define a function called azure_platform - Purpose: Describe the Azure Blob look-alike
fn azure_platform() -> Platform {
    // Return the description - Purpose: Hand it to the shared checks
    Platform {
        // Name - Purpose: Bucket names
        name: "azure",
        // Port - Purpose: Reachability
        port: 10000,
        // Opener - Purpose: The library's own emulator setting, which uses the public development account and key
        open: |container| operation_fingerprint::platform_microsoft_azure::platform_microsoft_azure_open_store_from_builder(object_store::azure::MicrosoftAzureBuilder::new().with_use_emulator(true), container, "devstoreaccount1"),
        // Creator - Purpose: Containers need a signed request
        create: |container| azure_container_call("PUT", container) == 201,
        // Remover - Purpose: Clean up
        delete: |container| { azure_container_call("DELETE", container); },
        // Address - Purpose: abfss form naming the public development account
        address: |container, path| format!("abfss://{container}@devstoreaccount1.dfs.core.windows.net/{path}"),
        // Seeding - Purpose: The store client writes directly
        seed: None,
        // Environment - Purpose: The standard emulator variable of the library
        environment: || vec![("AZURE_STORAGE_USE_EMULATOR".to_string(), "true".to_string())],
    }
}

// Define the structure called Bucket - Purpose: A unique bucket that is emptied and removed when the test ends, even when a check fails
struct Bucket<'a> { platform: &'a Platform, name: String }

// Implement cleanup - Purpose: Leave the shared emulators exactly as found
impl Drop for Bucket<'_> {
    // Define the drop - Purpose: Delete every object, then the bucket
    fn drop(&mut self) {
        // Build a runtime - Purpose: The store is asynchronous
        let runtime = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
        // Conditional block: when the store opens, empty it - Purpose: Some look-alikes refuse to remove a bucket that holds objects
        if self.platform.seed.is_none() && let Ok(store) = (self.platform.open)(&self.name) {
            // List the objects - Purpose: Find what to delete
            let metas = runtime.block_on(store.list(None).try_collect::<Vec<_>>()).unwrap_or_default();
            // Loop block: for each object, delete it - Purpose: Empty the bucket
            for meta in metas { let _ = runtime.block_on(store.delete(&meta.location)); }
        }
        // Remove the bucket - Purpose: Delete what this test created
        (self.platform.delete)(&self.name);
    }
}

// Define the structure called Site - Purpose: One platform, one adapter and one bucket together, so checks ask it for addresses and for writes
struct Site<'a> { platform: &'a Platform, adapter: &'a CloudStorage, bucket: &'a str }

// Implement the helpers - Purpose: Keep each check short
impl Site<'_> {
    // Define a function called at with a path - Purpose: The platform's address form of a path in this bucket
    fn at(&self, path: &str) -> String { (self.platform.address)(self.bucket, path) }
    // Define a function called put with a path and bytes - Purpose: Store an object through the adapter, or through the look-alike's own interface when the standard client cannot write to it
    fn put(&self, path: &str, bytes: &[u8]) {
        // Conditional block: seeded platforms use their own interface - Purpose: The adapter write is then tested separately and its refusal recorded
        if let Some(seed) = self.platform.seed { assert!(seed(self.bucket, path, bytes), "seeding {path} failed"); return; }
        // Write through the adapter - Purpose: The real write path
        self.adapter.storage_adapter_write_bytes(&self.at(path), bytes).unwrap();
    }
}

// Define a function called run_with with an adapter and arguments - Purpose: Run a whole command in process and capture its streams
fn run_with(adapter: &dyn StorageAdapter, arguments: &[&str]) -> (i32, String) {
    // Create the clock - Purpose: Fixed date
    let clock = FixedClock(CalendarDate { year: 2026, month: 12, day: 23 });
    // Create the buffers - Purpose: Capture output
    let (mut standard_output, mut standard_error) = (Vec::new(), Vec::new());
    // Build the arguments - Purpose: Program name first
    let argv: Vec<String> = std::iter::once("operation_fingerprint").chain(arguments.iter().copied()).map(|text| text.to_string()).collect();
    // Run - Purpose: The call under test
    let code = command_line_execute(&argv, adapter, &clock, &mut standard_output, &mut standard_error);
    // Return the code and the output - Purpose: Hand them to the check
    (code, String::from_utf8_lossy(&standard_output).to_string())
}

// Define a function called comparable_scan with a scan output text - Purpose: A finding identifier is a hash of its member locations, so drop it and sort the findings before comparing everything else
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
    // Return the document - Purpose: Hand it to the check
    document
}

// Define a function called run_program with a platform and arguments - Purpose: Run the real release-style binary with only the standard emulator variables, so no real credential can be found
fn run_program(platform: &Platform, arguments: &[&str]) -> (i32, String) {
    // Start the command - Purpose: The binary built with the same features as this test
    let mut command = std::process::Command::new(env!("CARGO_BIN_EXE_operation_fingerprint"));
    // Clear the environment - Purpose: Nothing from the real shell, such as a real cloud credential, may leak in
    command.env_clear().args(arguments).args(["--log_level", "error", "--current_date", "2026-12-23"]);
    // Loop block: for each emulator variable, set it - Purpose: The standard way to reach the look-alike
    for (key, value) in (platform.environment)() { command.env(key, value); }
    // Run it - Purpose: Capture code and output
    let output = command.output().unwrap();
    // Return code and text - Purpose: Hand them to the check
    (output.status.code().unwrap_or(-1), String::from_utf8_lossy(&output.stdout).to_string())
}

// Define a function called conformance_files - Purpose: Load every committed example input
fn conformance_files() -> Vec<(String, Vec<u8>)> {
    // Read the folder - Purpose: The committed inputs
    let mut names: Vec<String> = std::fs::read_dir("conformance/inputs").unwrap().map(|entry| entry.unwrap().file_name().to_string_lossy().to_string()).collect();
    // Sort the names - Purpose: Stable order
    names.sort();
    // Return the names with their bytes - Purpose: Keyed by name
    names.into_iter().map(|name| (name.clone(), std::fs::read(format!("conformance/inputs/{name}")).unwrap())).collect()
}

// Define a function called check_round_trip_and_existence with a site - Purpose: Write then read back byte for byte, and test existence for objects, folders and absent names
fn check_round_trip_and_existence(site: &Site) {
    // Name the pieces - Purpose: Short names keep the checks readable
    let (adapter, at) = (site.adapter, |path: &str| site.at(path));
    // Build bytes that cover every byte value - Purpose: Binary safety
    let bytes: Vec<u8> = (0..5000u32).map(|number| (number % 256) as u8).collect();
    // Write them - Purpose: The first half of the round trip
    site.put("round/trip.bin", &bytes);
    // Read them back - Purpose: The second half
    assert_eq!(adapter.storage_adapter_read_bytes(&at("round/trip.bin")).unwrap(), bytes);
    // Check the true answers - Purpose: An object and a non-empty folder exist
    assert!(adapter.storage_adapter_exists(&at("round/trip.bin")) && adapter.storage_adapter_exists(&at("round")));
    // Check the false answers - Purpose: Absent names do not exist
    assert!(!adapter.storage_adapter_exists(&at("round/absent.bin")) && !adapter.storage_adapter_exists(&at("absent_folder")));
    // Say it passed - Purpose: The test log names every check
    println!("ok: round trip and existence");
}

// Define a function called check_listing with a site - Purpose: Listing under a prefix is sorted whatever order the objects were written in
fn check_listing(site: &Site) {
    // Name the pieces - Purpose: Short names keep the checks readable
    let (adapter, at) = (site.adapter, |path: &str| site.at(path));
    // Loop block: write in an unsorted order - Purpose: The store must not decide the order
    for name in ["listing/c/d.txt", "listing/b.txt", "listing/a.txt"] { site.put(name, name.as_bytes()); }
    // List the prefix - Purpose: The call under test
    let listed = adapter.storage_adapter_list(&at("listing"), &[]).unwrap();
    // Build the expected addresses - Purpose: Sorted and complete
    let expected: Vec<String> = ["listing/a.txt", "listing/b.txt", "listing/c/d.txt"].iter().map(|name| at(name)).collect();
    // Compare - Purpose: Exact sorted equality
    assert_eq!(listed, expected);
    // Say it passed - Purpose: The test log names every check
    println!("ok: sorted listing");
}

// Define a function called check_missing_and_oversize with a site - Purpose: A missing object gives exit code three, and an oversized one is refused after a size request without being downloaded
fn check_missing_and_oversize(site: &Site) {
    // Name the pieces - Purpose: Short names keep the checks readable
    let (adapter, at) = (site.adapter, |path: &str| site.at(path));
    // Read a missing object - Purpose: The call under test
    let error = adapter.storage_adapter_read_bytes(&at("absent/missing.py")).unwrap_err();
    // Check the kind and the code - Purpose: Exit code three
    assert!(error.kind == ErrorKind::LocationError && error_model_exit_code(error.kind) == 3, "{}", error.message);
    // Run the hash command on it - Purpose: The whole command ends with exit code three
    assert_eq!(run_with(adapter, &["hash", &at("absent/missing.py"), "--log_level", "error"]).0, 3);
    // Store a large object - Purpose: Larger than the default limit of one million bytes
    site.put("big/big.py", &vec![b'#'; 1_500_000]);
    // Ask for its size - Purpose: The size request that must happen before any download
    assert_eq!(adapter.storage_adapter_size(&at("big/big.py")), Some(1_500_000));
    // Run the hash command - Purpose: The tool refuses the object from its size
    let (code, output) = run_with(adapter, &["hash", &at("big/big.py"), "--log_level", "error"]);
    // Check the warning - Purpose: The same file_too_large warning as for a local file
    assert!(code == 0 && output.contains("file_too_large") && output.contains("1500000"), "{output}");
    // Say it passed - Purpose: The test log names every check
    println!("ok: missing object gives exit code 3, oversized object refused after a size request");
}

// Define a function called check_headline with a site - Purpose: The scan and the hash on the emulator equal the same commands on the same files read locally, in process and through the real binary configured only by standard variables
fn check_headline(site: &Site) {
    // Name the pieces - Purpose: Short names keep the checks readable
    let (platform, adapter, bucket, at) = (site.platform, site.adapter, site.bucket, |path: &str| site.at(path));
    // Upload the example inputs - Purpose: The emulator holds the same files as the local folder
    for (name, bytes) in conformance_files() { site.put(&format!("inputs/{name}"), &bytes); }
    // Run the local scan - Purpose: The reference output
    let (local_code, local_output) = run_with(&LocalStorage, &["scan_repository", "conformance/inputs", "--log_level", "error", "--current_date", "2026-12-23"]);
    // Name the emulator root - Purpose: The only text allowed to differ
    let root = at("inputs");
    // Run the scan in process - Purpose: Real adapter, real emulator
    let (code, output) = run_with(adapter, &["scan_repository", &root, "--log_level", "error", "--current_date", "2026-12-23"]);
    // Compare - Purpose: Same exit code and same findings modulo the location text
    assert!(code == local_code && comparable_scan(&output.replace(&root, "conformance/inputs")) == comparable_scan(&local_output), "in-process scan differs");
    // Run the scan through the real binary - Purpose: The standard environment variables reach the real builders
    let (binary_code, binary_output) = run_program(platform, &["scan_repository", &root]);
    // Compare - Purpose: Same result again
    assert!(binary_code == local_code && comparable_scan(&binary_output.replace(&root, "conformance/inputs")) == comparable_scan(&local_output), "binary scan differs");
    // Hash one file locally - Purpose: The second headline command
    let (_, local_hash) = run_with(&LocalStorage, &["hash", "conformance/inputs/sample_standardize_training.py", "--log_level", "error", "--current_date", "2026-12-23"]);
    // Hash it through the binary - Purpose: Same file on the emulator
    let target = at("inputs/sample_standardize_training.py");
    // Run it - Purpose: The call under test
    let (hash_code, hash_output) = run_program(platform, &["hash", &target]);
    // Compare - Purpose: Byte-identical after the location text is normalized
    assert!(hash_code == 0 && hash_output.replace(&target, "conformance/inputs/sample_standardize_training.py") == local_hash, "binary hash differs");
    // Missing object through the binary - Purpose: Exit code three from the real program
    assert_eq!(run_program(platform, &["hash", &at("absent/missing.py")]).0, 3);
    // Say it passed - Purpose: The test log names every check
    println!("ok: scan and hash equal the local result for bucket {bucket}");
}

// Define a function called check_adapter_write with a site - Purpose: Writing through the adapter round-trips on a look-alike that accepts the standard client, and is refused with exit code three, never a crash, on one that does not
fn check_adapter_write(site: &Site) {
    // Write through the adapter - Purpose: The real write path
    let result = site.adapter.storage_adapter_write_bytes(&site.at("direct/written.bin"), b"direct write");
    // Conditional block: seeded platforms are look-alikes that refuse the standard upload - Purpose: Record the limit instead of hiding it
    if site.platform.seed.is_some() {
        // Check the refusal - Purpose: Exit code three
        assert!(result.as_ref().is_err_and(|error| error_model_exit_code(error.kind) == 3), "expected a clean refusal from this look-alike");
        // Say what happened - Purpose: The test log names the limit
        println!("limit: this look-alike refuses the standard upload, so the adapter write is refused with exit code 3");
        // Stop here - Purpose: There is nothing to read back
        return;
    }
    // Check the success and the read back - Purpose: Byte for byte
    assert!(result.is_ok() && site.adapter.storage_adapter_read_bytes(&site.at("direct/written.bin")).unwrap() == b"direct write");
    // Say it passed - Purpose: The test log names every check
    println!("ok: adapter write read back byte for byte");
}

// Define a function called check_platform with a platform - Purpose: Run every check against one emulator with its own unique bucket
fn check_platform(platform: &Platform) {
    // Check that the emulator answers - Purpose: Say plainly when it does not
    assert!(std::net::TcpStream::connect(("127.0.0.1", platform.port)).is_ok(), "the {} emulator does not answer on 127.0.0.1:{}", platform.name, platform.port);
    // Name the bucket - Purpose: Unique among the builders sharing the emulators
    let name = format!("operation-fingerprint-{}-{}", platform.name, std::process::id());
    // Create the bucket - Purpose: Emulators start empty
    assert!((platform.create)(&name), "the bucket {name} could not be created");
    // Arrange cleanup - Purpose: Runs even when a check panics
    let bucket = Bucket { platform, name };
    // Build the adapter - Purpose: The real adapter over a real platform store
    let adapter = CloudStorage::cloud_storage_new(Box::new(EmulatorFactory { open: platform.open })).unwrap();
    // Bundle the pieces - Purpose: Every check takes one argument
    let site = Site { platform, adapter: &adapter, bucket: &bucket.name };
    // Run the checks in order - Purpose: Each prints its own line
    check_round_trip_and_existence(&site);
    // Run the listing check - Purpose: Sorted listing
    check_listing(&site);
    // Run the failure checks - Purpose: Missing and oversized
    check_missing_and_oversize(&site);
    // Run the headline checks - Purpose: Same result as local
    check_headline(&site);
    // Run the write check - Purpose: Writing through the adapter either works or is refused cleanly
    check_adapter_write(&site);
}

// Apply the attribute below to the next item - Purpose: Build this test only with its platform feature
#[cfg(feature = "google_cloud")]
// Mark as a test - Purpose: Run under the test harness
#[test]
// Define the test - Purpose: Every check against the Google Cloud Storage look-alike, fake-gcs-server
fn test_google_cloud_emulator() { if emulator_enabled("google_cloud") { check_platform(&google_platform()); } }

// Apply the attribute below to the next item - Purpose: Build this test only with its platform feature
#[cfg(feature = "amazon_web_services")]
// Mark as a test - Purpose: Run under the test harness
#[test]
// Define the test - Purpose: Every check against the Amazon S3 look-alike, moto
fn test_amazon_web_services_emulator() { if emulator_enabled("amazon_web_services") { check_platform(&amazon_platform()); } }

// Apply the attribute below to the next item - Purpose: Build this test only with its platform feature
#[cfg(feature = "microsoft_azure")]
// Mark as a test - Purpose: Run under the test harness
#[test]
// Define the test - Purpose: Every check against the Azure Blob look-alike, Azurite
fn test_microsoft_azure_emulator() { if emulator_enabled("microsoft_azure") { check_platform(&azure_platform()); } }
