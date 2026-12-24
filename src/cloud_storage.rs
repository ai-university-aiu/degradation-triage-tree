// Import the error helpers - Purpose: Every failure here is an unreadable location
use crate::error_model::{Outcome, TriageError, error_model_internal, error_model_unreadable};
// Import the location parser - Purpose: Split addresses into platform, container and path
use crate::location::{Location, Platform, location_parse};
// Import the trait and the local adapter - Purpose: Local paths behave exactly as in the default build
use crate::storage_adapter::{LocalStorage, StorageAdapter};
// Import the store interface - Purpose: One open source interface for all three platforms
use object_store::{ObjectStore, ObjectStoreExt, path::Path as ObjectPath};
// Import stream reading - Purpose: Stop reading a large object early
use futures::StreamExt;
// Import shared pointers - Purpose: Stores are shared
use std::sync::Arc;

// Define the trait called CloudStoreFactory - Purpose: The seam where tests replace a platform with a stand-in
pub trait CloudStoreFactory {
    // Declare opening a store - Purpose: One store for the container of a location
    fn cloud_storage_open_store(&self, location: &Location) -> Outcome<Arc<dyn ObjectStore>>;
}

// Define the structure called EnvironmentStoreFactory - Purpose: The real factory, using each platform's standard credential search
pub struct EnvironmentStoreFactory;

// Implement the real factory - Purpose: Only the platform files name a vendor client
impl CloudStoreFactory for EnvironmentStoreFactory {
    // Define opening - Purpose: One arm for each platform that is built
    fn cloud_storage_open_store(&self, location: &Location) -> Outcome<Arc<dyn ObjectStore>> {
        // Choose by platform - Purpose: An absent feature falls through to the refusal
        match location.platform {
            // Arm for Google Cloud - Purpose: Only when built
            #[cfg(feature = "google_cloud")]
            // Open the Google store - Purpose: The platform file builds it
            Platform::GoogleCloud => crate::platform_google_cloud::platform_google_cloud_open_from_environment(&location.container),
            // Arm for Amazon - Purpose: Only when built
            #[cfg(feature = "amazon_web_services")]
            // Open the Amazon store - Purpose: The platform file builds it
            Platform::AmazonWebServices => crate::platform_amazon_web_services::platform_amazon_web_services_open_from_environment(&location.container),
            // Arm for Azure - Purpose: Only when built
            #[cfg(feature = "microsoft_azure")]
            // Open the Azure store - Purpose: The platform file builds it
            Platform::MicrosoftAzure => crate::platform_microsoft_azure::platform_microsoft_azure_open_from_environment(&location.container, &location.account),
            // Apply the attribute to the refusal arm - Purpose: With every feature built only local reaches it
            #[allow(unreachable_patterns)]
            // Arm for a platform that is not built - Purpose: Name the feature
            other => Err(error_model_unreadable(&format!("this location needs the feature {}, which is not built into this program", match other { Platform::GoogleCloud => "google_cloud", Platform::AmazonWebServices => "amazon_web_services", Platform::MicrosoftAzure => "microsoft_azure", Platform::Local => "none, because a local path is not a cloud location" }))),
        }
    }
}

// Define a function called cloud_storage_failure with a verb, a location and an error - Purpose: Give a plain reason without copying the client's text, which could carry addresses or tokens
fn cloud_storage_failure(verb: &str, location: &str, error: object_store::Error) -> TriageError {
    // Choose the reason - Purpose: Three are enough
    let reason = match error { object_store::Error::NotFound { .. } => "the object was not found", object_store::Error::PermissionDenied { .. } | object_store::Error::Unauthenticated { .. } => "access was denied or credentials are missing", _ => "the store could not be reached or refused the request" };
    // Return the error - Purpose: Exit code three
    error_model_unreadable(&format!("cannot {verb} {location}: {reason}"))
}

// Define the structure called CloudStorage - Purpose: The adapter that serves local paths and the three cloud forms
pub struct CloudStorage { factory: Box<dyn CloudStoreFactory>, runtime: tokio::runtime::Runtime }

// Implement the helpers - Purpose: Keep the trait methods short
impl CloudStorage {
    // Define a function called cloud_storage_new with a factory - Purpose: Build the adapter and a one-thread runtime for the asynchronous client
    pub fn cloud_storage_new(factory: Box<dyn CloudStoreFactory>) -> Outcome<CloudStorage> {
        // Build the runtime - Purpose: Clocks and network on this thread
        let runtime = tokio::runtime::Builder::new_current_thread().enable_all().build().map_err(|_| error_model_internal("the runtime for cloud storage could not be started"))?;
        // Return the adapter - Purpose: Ready
        Ok(CloudStorage { factory, runtime })
    }

    // Define a function called cloud_storage_open with a parsed location and its text - Purpose: The store and object path of a cloud location
    fn cloud_storage_open(&self, parsed: &Location, location: &str) -> Outcome<(Arc<dyn ObjectStore>, ObjectPath)> {
        // Conditional block: a bare container names no object - Purpose: Refuse
        if parsed.path.is_empty() { return Err(error_model_unreadable(&format!("the location {location} names a container and no object"))); }
        // Parse the object path - Purpose: The client refuses odd characters
        let path = ObjectPath::parse(&parsed.path).map_err(|_| error_model_unreadable(&format!("the location {location} has a path the store cannot accept")))?;
        // Return the store and path - Purpose: Ready for a request
        Ok((self.factory.cloud_storage_open_store(parsed)?, path))
    }
}

// Implement the adapter - Purpose: One door for every location form
impl StorageAdapter for CloudStorage {
    // Define reading - Purpose: Stream the object and stop just past the limit
    fn storage_adapter_read_bytes(&self, location: &str, limit: usize) -> Outcome<Vec<u8>> {
        // Parse the location - Purpose: Learn the platform
        let parsed = location_parse(location)?;
        // Conditional block: local paths use the local adapter - Purpose: Unchanged behaviour
        if parsed.platform == Platform::Local { return LocalStorage.storage_adapter_read_bytes(location, limit); }
        // Open the store - Purpose: Prepare the request
        let (store, path) = self.cloud_storage_open(&parsed, location)?;
        // Read the chunks - Purpose: Never hold much more than the limit
        self.runtime.block_on(async {
            // Start the download - Purpose: A stream of chunks
            let mut stream = store.get(&path).await?.into_stream();
            // Create the buffer - Purpose: Collect
            let mut bytes: Vec<u8> = Vec::new();
            // Loop block: take chunks until the end or past the limit - Purpose: Bounded
            while bytes.len() <= limit && let Some(chunk) = stream.next().await { bytes.extend_from_slice(&chunk?); }
            // Cut to one byte past the limit - Purpose: Same contract as the local adapter
            bytes.truncate(limit.saturating_add(1));
            // Return the bytes - Purpose: Done
            Ok(bytes)
        // Turn a client failure into exit code three - Purpose: Name the location and a safe reason
        }).map_err(|error| cloud_storage_failure("read", location, error))
    }
    // Define writing - Purpose: Store one object
    fn storage_adapter_write_bytes(&self, location: &str, bytes: &[u8]) -> Outcome<()> {
        // Parse the location - Purpose: Learn the platform
        let parsed = location_parse(location)?;
        // Conditional block: local paths use the local adapter - Purpose: Unchanged behaviour
        if parsed.platform == Platform::Local { return LocalStorage.storage_adapter_write_bytes(location, bytes); }
        // Open the store - Purpose: Prepare the request
        let (store, path) = self.cloud_storage_open(&parsed, location)?;
        // Put the bytes - Purpose: A failure is exit code three
        self.runtime.block_on(store.put(&path, bytes.to_vec().into())).map(|_| ()).map_err(|error| cloud_storage_failure("write", location, error))
    }
}
