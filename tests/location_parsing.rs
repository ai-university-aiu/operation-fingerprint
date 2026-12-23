// Import the error kind - Purpose: Check that bad locations give the location error
use operation_fingerprint::error_model::ErrorKind;
// Import the parser and its types - Purpose: The code under test
use operation_fingerprint::location::{location_parse, LocationPlatform};

// Define a function called assert_parsed with a text and the expected parts - Purpose: Check one good location in one line
fn assert_parsed(text: &str, platform: LocationPlatform, container: &str, account: &str, path: &str) {
    // Parse the text - Purpose: The call under test
    let parsed = location_parse(text).unwrap();
    // Compare every part - Purpose: A wrong split would read the wrong object
    assert_eq!((parsed.platform, parsed.container.as_str(), parsed.account.as_str(), parsed.path.as_str()), (platform, container, account, path), "{text}");
}

// Define a function called assert_refused with a text - Purpose: Check one bad location in one line
fn assert_refused(text: &str) {
    // Parse the text - Purpose: The call under test
    let error = location_parse(text).unwrap_err();
    // Check the kind - Purpose: Bad locations map to exit code three
    assert_eq!(error.kind, ErrorKind::LocationError, "{text}");
}

// Mark as a test - Purpose: Run under the test harness
#[test]
// Define the test - Purpose: Good forms of the three cloud schemes split into platform, container and path
fn test_good_cloud_forms_are_split() {
    // Google form - Purpose: gs bucket and nested path
    assert_parsed("gs://bucket/dir/file.py", LocationPlatform::GoogleCloud, "bucket", "", "dir/file.py");
    // Amazon form - Purpose: s3 bucket and nested path
    assert_parsed("s3://bucket/a/b/c.sql", LocationPlatform::AmazonWebServices, "bucket", "", "a/b/c.sql");
    // Azure full form - Purpose: container at account host
    assert_parsed("abfss://box@account.dfs.core.windows.net/x/y.py", LocationPlatform::MicrosoftAzure, "box", "account", "x/y.py");
    // Azure short form - Purpose: the account comes from the standard environment variable later
    assert_parsed("abfss://box/x/y.py", LocationPlatform::MicrosoftAzure, "box", "", "x/y.py");
}

// Mark as a test - Purpose: Run under the test harness
#[test]
// Define the test - Purpose: Trailing slashes are dropped and an empty path names the container root
fn test_trailing_slash_and_empty_path() {
    // Trailing slash - Purpose: A folder address names the same folder
    assert_parsed("gs://bucket/dir/", LocationPlatform::GoogleCloud, "bucket", "", "dir");
    // Several trailing slashes - Purpose: Still the same folder
    assert_parsed("s3://bucket/dir///", LocationPlatform::AmazonWebServices, "bucket", "", "dir");
    // Container only - Purpose: Empty path
    assert_parsed("s3://bucket", LocationPlatform::AmazonWebServices, "bucket", "", "");
    // Container with a slash - Purpose: Empty path as well
    assert_parsed("abfss://box@account.dfs.core.windows.net/", LocationPlatform::MicrosoftAzure, "box", "account", "");
}

// Mark as a test - Purpose: Run under the test harness
#[test]
// Define the test - Purpose: Dotted segments, empty segments and odd authorities are refused
fn test_bad_forms_are_refused() {
    // Loop block: for each bad text, check the refusal - Purpose: Path traversal must never reach a store
    for text in ["gs://bucket/../secret", "gs://bucket/a/./b", "s3://bucket/a/../../b", "gs://bucket/a//b", "gs://bucket/%2e%2e/x", "gs://bucket/%2E/x", "gs://bucket/.", "gs://", "gs:///x", "s3://", "s3://user:pw@bucket/x", "s3://bucket:80/x", "abfss://", "abfss://@account.dfs.core.windows.net/x", "abfss://box@evil.example.com/x", "abfss://box@.dfs.core.windows.net/x", "abfss://box@a.b.dfs.core.windows.net/x", "", "   "] { assert_refused(text); }
}

// Mark as a test - Purpose: Run under the test harness
#[test]
// Define the test - Purpose: Local paths are unchanged by the cloud work
fn test_local_paths_stay_local() {
    // Plain relative path - Purpose: Unchanged
    assert_parsed("conformance/inputs/a.py", LocationPlatform::Local, "", "", "conformance/inputs/a.py");
    // Path with dots - Purpose: Local paths are not checked for dots, exactly as before
    assert_parsed("../x/a.py", LocationPlatform::Local, "", "", "../x/a.py");
}
