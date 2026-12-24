// Import the error helpers - Purpose: Size and syntax problems are schema errors
use crate::error_model::{Outcome, error_model_configuration};
// Import the storage trait - Purpose: Files arrive through it
use crate::storage_adapter::StorageAdapter;
// Import the strict parser - Purpose: Refuse repeated keys
use crate::strict_json::strict_json_parse;
// Import JSON values - Purpose: The result
use serde_json::Value;

// Define the constant called DOCUMENT_LIMIT - Purpose: Inputs larger than one mebibyte are refused
pub const DOCUMENT_LIMIT: usize = 1_048_576;

// Define a function called document_reading_load with a location and a storage - Purpose: Read, bound and parse one input file
pub fn document_reading_load(location: &str, storage: &dyn StorageAdapter) -> Outcome<Value> {
    // Read the bytes - Purpose: At most one past the limit
    let bytes = storage.storage_adapter_read_bytes(location, DOCUMENT_LIMIT)?;
    // Conditional block: too large - Purpose: Refuse before parsing
    if bytes.len() > DOCUMENT_LIMIT { return Err(error_model_configuration(&format!("the file {location} is larger than {DOCUMENT_LIMIT} bytes"))); }
    // Parse it - Purpose: Name the file in any failure
    strict_json_parse(&bytes).map_err(|reason| error_model_configuration(&format!("the file {location} is not acceptable JSON: {reason}")))
}
