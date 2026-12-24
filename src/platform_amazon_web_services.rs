// Import the error helper - Purpose: A store that cannot be set up is an unreadable location
use crate::error_model::{Outcome, error_model_unreadable};
// Import the builder - Purpose: The only place this vendor's client is named
use object_store::aws::AmazonS3Builder;
// Import the store trait - Purpose: Return the common type
use object_store::ObjectStore;
// Import shared pointers - Purpose: Share the store
use std::sync::Arc;

// Define a function called platform_amazon_web_services_open_from_environment with a bucket - Purpose: Open a store with the standard Amazon variables, files and attached identity
pub fn platform_amazon_web_services_open_from_environment(bucket: &str) -> Outcome<Arc<dyn ObjectStore>> {
    // Build the store - Purpose: The client's error text is not copied
    let store = AmazonS3Builder::from_env().with_bucket_name(bucket).build().map_err(|_| error_model_unreadable(&format!("the store for s3://{bucket} could not be set up; check the standard Amazon credentials and region")))?;
    // Return the store - Purpose: Ready
    Ok(Arc::new(store))
}
