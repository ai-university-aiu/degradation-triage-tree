// Import the hash - Purpose: SHA-256 from the RustCrypto project
use sha2::{Digest, Sha256};
// Import JSON values - Purpose: Documents are hashed in canonical form
use serde_json::Value;

// Define a function called canonical_hashing_text with a value - Purpose: Keys sorted and no extra spaces, whatever order the value holds them in
pub fn canonical_hashing_text(value: &Value) -> String {
    // Conditional block: choose by kind - Purpose: Only objects and lists have layout
    match value {
        // Arm for objects - Purpose: Sort the keys explicitly
        Value::Object(entries) => {
            // Sort the names - Purpose: One order on every platform
            let mut names: Vec<&String> = entries.keys().collect();
            // Sort - Purpose: By bytes
            names.sort();
            // Join the entries - Purpose: No spaces
            let parts: Vec<String> = names.into_iter().map(|name| format!("{}:{}", Value::from(name.as_str()), canonical_hashing_text(&entries[name]))).collect();
            // Return the object text - Purpose: Braces
            format!("{{{}}}", parts.join(","))
        }
        // Arm for lists - Purpose: Order is meaningful and kept
        Value::Array(items) => format!("[{}]", items.iter().map(canonical_hashing_text).collect::<Vec<_>>().join(",")),
        // Arm for plain values - Purpose: The standard spelling
        other => other.to_string(),
    }
}

// Define a function called canonical_hashing_digest with bytes - Purpose: SHA-256 written as lowercase hexadecimal
pub fn canonical_hashing_digest(bytes: &[u8]) -> String { Sha256::digest(bytes).iter().map(|byte| format!("{byte:02x}")).collect() }

// Define a function called canonical_hashing_hash with a document - Purpose: The hash of the canonical form
pub fn canonical_hashing_hash(value: &Value) -> String { canonical_hashing_digest(canonical_hashing_text(value).as_bytes()) }
