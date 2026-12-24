// Import the error helper - Purpose: A store that cannot be set up is an unreadable location
use crate::error_model::{Outcome, error_model_unreadable};
// Import the builder - Purpose: The only place this vendor's client is named
use object_store::azure::MicrosoftAzureBuilder;
// Import the store trait - Purpose: Return the common type
use object_store::ObjectStore;
// Import shared pointers - Purpose: Share the store
use std::sync::Arc;

// Define a function called platform_microsoft_azure_open with a builder, a container and an account - Purpose: Finish a store from any builder, so tests can pass one that reads no real settings
pub fn platform_microsoft_azure_open(builder: MicrosoftAzureBuilder, container: &str, account: &str) -> Outcome<Arc<dyn ObjectStore>> {
    // Name the container - Purpose: Every address has one
    let mut named = builder.with_container_name(container);
    // Conditional block: an account in the address wins - Purpose: Otherwise the standard variable supplies it
    if !account.is_empty() { named = named.with_account(account); }
    // Build the store - Purpose: The client's error text is not copied
    let store = named.build().map_err(|_| error_model_unreadable(&format!("the Azure store for container {container} could not be set up; name the account and check the credentials")))?;
    // Return the store - Purpose: Ready
    Ok(Arc::new(store))
}

// Define a function called platform_microsoft_azure_open_from_environment with a container and an account - Purpose: Open a store with the standard Azure settings
pub fn platform_microsoft_azure_open_from_environment(container: &str, account: &str) -> Outcome<Arc<dyn ObjectStore>> { platform_microsoft_azure_open(MicrosoftAzureBuilder::from_env(), container, account) }
