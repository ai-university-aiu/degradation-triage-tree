// Import the error helpers - Purpose: Every failure here is an unreadable location
use crate::error_model::{Outcome, error_model_unreadable};
// Import the location parser - Purpose: Refuse cloud addresses honestly
use crate::location::{Platform, location_parse};
// Import reading with a limit - Purpose: Never read without bound
use std::io::Read;

// Define the trait called StorageAdapter - Purpose: The only door through which the program touches stored files
pub trait StorageAdapter {
    // Declare reading - Purpose: Return the bytes, stopping at most one byte past the limit so the caller can tell that a file is too large
    fn storage_adapter_read_bytes(&self, location: &str, limit: usize) -> Outcome<Vec<u8>>;
    // Declare writing - Purpose: Store bytes at one location
    fn storage_adapter_write_bytes(&self, location: &str, bytes: &[u8]) -> Outcome<()>;
}

// Define the structure called LocalStorage - Purpose: The always-built open source adapter for local files
pub struct LocalStorage;

// Define a function called storage_adapter_require_local with a location - Purpose: Name the missing build feature instead of failing strangely
fn storage_adapter_require_local(location: &str) -> Outcome<()> {
    // Parse the address - Purpose: Learn the platform
    let platform = location_parse(location)?.platform;
    // Choose the feature name - Purpose: Local paths need none
    let feature = match platform { Platform::Local => return Ok(()), Platform::GoogleCloud => "google_cloud", Platform::AmazonWebServices => "amazon_web_services", Platform::MicrosoftAzure => "microsoft_azure" };
    // Return the refusal - Purpose: Exit code three
    Err(error_model_unreadable(&format!("the location {location} needs the feature {feature}, which is not built into this program")))
}

// Implement the trait for local files - Purpose: The baseline that needs no account
impl StorageAdapter for LocalStorage {
    // Define reading - Purpose: Bounded read of one file
    fn storage_adapter_read_bytes(&self, location: &str, limit: usize) -> Outcome<Vec<u8>> {
        // Refuse cloud addresses - Purpose: This adapter is local
        storage_adapter_require_local(location)?;
        // Build the failure text - Purpose: Name the location and the reason
        let fail = |error: std::io::Error| error_model_unreadable(&format!("cannot read {location}: {}", error.kind()));
        // Open the file - Purpose: A missing file fails here
        let file = std::fs::File::open(location).map_err(fail)?;
        // Read up to one byte past the limit - Purpose: An endless file cannot exhaust memory
        let mut bytes = Vec::new();
        // Read - Purpose: A folder fails here
        file.take(limit as u64 + 1).read_to_end(&mut bytes).map_err(fail)?;
        // Return the bytes - Purpose: Hand them on
        Ok(bytes)
    }
    // Define writing - Purpose: Write one local file
    fn storage_adapter_write_bytes(&self, location: &str, bytes: &[u8]) -> Outcome<()> {
        // Refuse cloud addresses - Purpose: This adapter is local
        storage_adapter_require_local(location)?;
        // Write the file - Purpose: A failure is exit code three
        std::fs::write(location, bytes).map_err(|error| error_model_unreadable(&format!("cannot write {location}: {}", error.kind())))
    }
}
