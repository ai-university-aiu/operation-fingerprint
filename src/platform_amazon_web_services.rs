// Import the error helper - Purpose: Report setup failures as location errors
use crate::error_model::{error_model_location, Outcome};
// Import the Amazon builder - Purpose: The only place the Amazon Simple Storage Service client is named
use object_store::aws::AmazonS3Builder;
// Import the store trait - Purpose: Return one common type
use object_store::ObjectStore;
// Import Arc from std - Purpose: Share the store
use std::sync::Arc;

// Define a function called platform_amazon_web_services_open_store_from_builder with a builder and a bucket - Purpose: Finish a store from any builder so tests can pass a builder that reads no real environment
pub fn platform_amazon_web_services_open_store_from_builder(builder: AmazonS3Builder, bucket: &str) -> Outcome<Arc<dyn ObjectStore>> {
    // Build the store - Purpose: The error text is not copied because it could name a credential file
    let store = builder.with_bucket_name(bucket).build().map_err(|_| error_model_location(&format!("the Amazon store for s3://{bucket} could not be set up; check the standard Amazon credentials and region settings")))?;
    // Return the store - Purpose: Hand it to the adapter
    Ok(Arc::new(store))
}

// Define a function called platform_amazon_web_services_open_store with a bucket - Purpose: Open a store with the standard credential search
pub fn platform_amazon_web_services_open_store(bucket: &str) -> Outcome<Arc<dyn ObjectStore>> {
    // Start from the environment - Purpose: Variables, credential files and the attached service identity are searched by the platform
    platform_amazon_web_services_open_store_from_builder(AmazonS3Builder::from_env(), bucket)
}
