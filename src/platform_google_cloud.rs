// Import the error helper - Purpose: A store that cannot be set up is an unreadable location
use crate::error_model::{Outcome, error_model_unreadable};
// Import the builder - Purpose: The only place this vendor's client is named
use object_store::gcp::GoogleCloudStorageBuilder;
// Import the store trait - Purpose: Return the common type
use object_store::ObjectStore;
// Import shared pointers - Purpose: Share the store
use std::sync::Arc;

// Define a function called platform_google_cloud_emulator with a builder and a host - Purpose: Follow the standard emulator convention, with a placeholder instead of any real credential
fn platform_google_cloud_emulator(builder: GoogleCloudStorageBuilder, host: &str) -> GoogleCloudStorageBuilder {
    // Add the plain web scheme to a bare host - Purpose: The convention allows host and port
    let base = if host.contains("://") { host.to_string() } else { format!("http://{host}") };
    // Make a placeholder credential - Purpose: The client's write path asks for one; this text is not a secret and names no account
    let placeholder: object_store::gcp::GcpCredentialProvider = Arc::new(object_store::StaticCredentialProvider::new(object_store::gcp::GcpCredential { bearer: "local-emulator-placeholder".to_string() }));
    // Point at the host - Purpose: No signing and no credential search
    builder.with_base_url(&base).with_skip_signature(true).with_credentials(placeholder).with_client_options(object_store::ClientOptions::new().with_allow_http(true))
}

// Define a function called platform_google_cloud_open_from_environment with a bucket - Purpose: Open a store with the standard Google settings, or an emulator when its variable is set
pub fn platform_google_cloud_open_from_environment(bucket: &str) -> Outcome<Arc<dyn ObjectStore>> {
    // Read the emulator variable - Purpose: The same one other Google client libraries honour
    let host = std::env::var("STORAGE_EMULATOR_HOST").unwrap_or_default();
    // Choose the builder - Purpose: A blank variable changes nothing
    let builder = if host.trim().is_empty() { GoogleCloudStorageBuilder::from_env() } else { platform_google_cloud_emulator(GoogleCloudStorageBuilder::new(), host.trim()) };
    // Build the store - Purpose: The client's error text is not copied
    let store = builder.with_bucket_name(bucket).build().map_err(|_| error_model_unreadable(&format!("the store for gs://{bucket} could not be set up; check the standard Google credentials")))?;
    // Return the store - Purpose: Ready
    Ok(Arc::new(store))
}
