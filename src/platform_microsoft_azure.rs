// Import the error helper - Purpose: Report setup failures as location errors
use crate::error_model::{error_model_location, Outcome};
// Import the Azure builder - Purpose: The only place the Azure Blob Storage client is named
use object_store::azure::MicrosoftAzureBuilder;
// Import the store trait - Purpose: Return one common type
use object_store::ObjectStore;
// Import Arc from std - Purpose: Share the store
use std::sync::Arc;

// Define a function called platform_microsoft_azure_open_store_from_builder with a builder, a container and an account - Purpose: Finish a store from any builder so tests can pass a builder that reads no real environment
pub fn platform_microsoft_azure_open_store_from_builder(builder: MicrosoftAzureBuilder, container: &str, account: &str) -> Outcome<Arc<dyn ObjectStore>> {
    // Add the container - Purpose: The address always names one
    let mut named = builder.with_container_name(container);
    // Conditional block: an account in the address wins - Purpose: Otherwise the standard environment variable supplies it
    if !account.is_empty() { named = named.with_account(account); }
    // Build the store - Purpose: The error text is not copied because it could name a credential file
    let store = named.build().map_err(|_| error_model_location(&format!("the Azure store for container {container} could not be set up; name the account in the address or set the standard account variable, and check the credentials")))?;
    // Return the store - Purpose: Hand it to the adapter
    Ok(Arc::new(store))
}

// Define a function called platform_microsoft_azure_open_store with a container and an account - Purpose: Open a store with the standard credential search
pub fn platform_microsoft_azure_open_store(container: &str, account: &str) -> Outcome<Arc<dyn ObjectStore>> {
    // Start from the environment - Purpose: Variables, credential files and the attached service identity are searched by the platform
    platform_microsoft_azure_open_store_from_builder(MicrosoftAzureBuilder::from_env(), container, account)
}
