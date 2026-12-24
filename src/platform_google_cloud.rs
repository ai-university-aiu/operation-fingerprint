// Import the error helper - Purpose: Report setup failures as location errors
use crate::error_model::{error_model_location, Outcome};
// Import the Google builder - Purpose: The only place the Google Cloud Storage client is named
use object_store::gcp::GoogleCloudStorageBuilder;
// Import the store trait - Purpose: Return one common type
use object_store::ObjectStore;
// Import Arc from std - Purpose: Share the store
use std::sync::Arc;

// Define a function called platform_google_cloud_open_store_from_builder with a builder and a bucket - Purpose: Finish a store from any builder so tests can pass a builder that reads no real environment
pub fn platform_google_cloud_open_store_from_builder(builder: GoogleCloudStorageBuilder, bucket: &str) -> Outcome<Arc<dyn ObjectStore>> {
    // Build the store - Purpose: The error text is not copied because it could name a credential file
    let store = builder.with_bucket_name(bucket).build().map_err(|_| error_model_location(&format!("the Google Cloud store for gs://{bucket} could not be set up; check the standard Google credentials and settings")))?;
    // Return the store - Purpose: Hand it to the adapter
    Ok(Arc::new(store))
}

// Define a function called platform_google_cloud_apply_emulator with a builder and an emulator host - Purpose: Point the builder at a local storage look-alike the way the standard Google emulator convention does, without credentials
pub fn platform_google_cloud_apply_emulator(builder: GoogleCloudStorageBuilder, host: &str) -> GoogleCloudStorageBuilder {
    // Add the plain web scheme when the host has none - Purpose: The convention allows a bare host and port such as 127.0.0.1:4443
    let base = if host.contains("://") { host.to_string() } else { format!("http://{host}") };
    // Build a fixed placeholder credential - Purpose: The store client's write path always asks for a credential even when signing is skipped, and would otherwise search for a real one on the network; this text is not a secret and names no account
    let placeholder: object_store::gcp::GcpCredentialProvider = Arc::new(object_store::StaticCredentialProvider::new(object_store::gcp::GcpCredential { bearer: "local-emulator-placeholder".to_string() }));
    // Point at the host and use the placeholder - Purpose: A local look-alike needs no real credential, and none must be searched for or sent
    builder.with_base_url(&base).with_skip_signature(true).with_credentials(placeholder)
}

// Define a function called platform_google_cloud_open_store with a bucket - Purpose: Open a store with the standard credential search
pub fn platform_google_cloud_open_store(bucket: &str) -> Outcome<Arc<dyn ObjectStore>> {
    // Start from the environment - Purpose: Variables, credential files and the attached service identity are searched by the platform
    let builder = GoogleCloudStorageBuilder::from_env();
    // Read the standard emulator variable - Purpose: The same variable the other Google client libraries honor for a local look-alike
    let emulator = std::env::var("STORAGE_EMULATOR_HOST").unwrap_or_default();
    // Conditional block: an emulator host is set - Purpose: Use it instead of the real service
    let chosen = if emulator.trim().is_empty() { builder } else { platform_google_cloud_apply_emulator(builder, emulator.trim()) };
    // Finish the store - Purpose: Same error handling as every other path
    platform_google_cloud_open_store_from_builder(chosen, bucket)
}
