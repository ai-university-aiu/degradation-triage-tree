// Build these tests only with a cloud feature - Purpose: The default build has no cloud code
#![cfg(feature = "cloud_storage")]
// Declare the shared helpers - Purpose: Reuse the builders
mod common;
// Import the helpers - Purpose: Build documents and run commands
use common::*;
// Import the cloud adapter - Purpose: The adapter under test
use degradation_triage_tree::cloud_storage::{CloudStorage, CloudStoreFactory};
// Import the error types - Purpose: The factory returns them
use degradation_triage_tree::error_model::Outcome;
// Import the location type - Purpose: The factory receives it
use degradation_triage_tree::location::Location;
// Import the storage trait - Purpose: Call the adapter through the same door as the program
use degradation_triage_tree::storage_adapter::StorageAdapter;
// Import the in-memory store - Purpose: A simulated cloud store
use object_store::{ObjectStore, memory::InMemory};
// Import shared pointers - Purpose: One store for every container
use std::sync::Arc;
// Import JSON values - Purpose: Build inputs
use serde_json::json;

// Define the structure called MemoryFactory - Purpose: Hand out one simulated store
struct MemoryFactory(Arc<InMemory>);

// Implement the factory - Purpose: Replace the real platforms
impl CloudStoreFactory for MemoryFactory {
    // Define opening - Purpose: Same store for every location
    fn cloud_storage_open_store(&self, _location: &Location) -> Outcome<Arc<dyn ObjectStore>> { Ok(self.0.clone()) }
}

// Define a function called adapter - Purpose: The real adapter over a simulated store
fn adapter() -> CloudStorage { CloudStorage::cloud_storage_new(Box::new(MemoryFactory(Arc::new(InMemory::new())))).unwrap() }

// Mark as a test - Purpose: Run under the test harness
#[test]
// Define the test - Purpose: Each address form reads inputs and writes the report through a whole command
fn test_each_cloud_form_evaluates_and_writes() {
    // Create the adapter - Purpose: Shared by the three forms
    let storage = adapter();
    // Loop block: each address form - Purpose: Google, Amazon and both Azure forms
    for root in ["gs://bucket/dir", "s3://bucket/dir", "abfss://box@account.dfs.core.windows.net/dir", "abfss://other/dir"] {
        // Name the three objects - Purpose: Two inputs and one output
        let (rules, facts, out) = (format!("{root}/rules.json"), format!("{root}/facts.json"), format!("{root}/report.json"));
        // Write the inputs - Purpose: Seed
        storage.storage_adapter_write_bytes(&rules, default_rules().to_string().as_bytes()).unwrap();
        // Write the facts - Purpose: Seed
        storage.storage_adapter_write_bytes(&facts, healthy_with(&[("schema_changed", json!(true))]).to_string().as_bytes()).unwrap();
        // Evaluate - Purpose: Whole command
        let result = run(&storage, &["evaluate", "--facts", &facts, "--rules", &rules, "--out", &out]);
        // Check - Purpose: Success and a readable report
        assert_eq!(result.code, 0, "{root}: {}", result.error);
        // Check the report - Purpose: It names the cause
        assert!(String::from_utf8(storage.storage_adapter_read_bytes(&out, 1_048_576).unwrap()).unwrap().contains("single_cause"));
    }
}

// Mark as a test - Purpose: Run under the test harness
#[test]
// Define the test - Purpose: Large objects are cut off, and failures are unreadable locations
fn test_cloud_reading_is_bounded_and_failures_are_exit_three() {
    // Create the adapter - Purpose: Simulated store
    let storage = adapter();
    // Write a large object - Purpose: Over the limit
    storage.storage_adapter_write_bytes("s3://bucket/big", &[b' '; 5000]).unwrap();
    // Check the cut - Purpose: Exactly one byte past the limit
    assert_eq!(storage.storage_adapter_read_bytes("s3://bucket/big", 10).unwrap().len(), 11);
    // Loop block: a missing object, a bare container and an unknown scheme - Purpose: All fail
    for location in ["s3://bucket/absent", "gs://bucket", "ftp://x/y"] {
        // Check - Purpose: Refused
        assert!(storage.storage_adapter_read_bytes(location, 10).is_err(), "{location}");
    }
    // Check local paths still work through this adapter - Purpose: Unchanged behaviour
    assert!(storage.storage_adapter_read_bytes("default_rules/default_rules.json", 1_048_576).is_ok());
}

// Apply the attribute below to the next item - Purpose: Only meaningful when one platform is absent
#[cfg(not(all(feature = "google_cloud", feature = "amazon_web_services", feature = "microsoft_azure")))]
// Mark as a test - Purpose: Run under the test harness
#[test]
// Define the test - Purpose: An address whose platform is not built names the missing feature
fn test_missing_platform_feature_is_named() {
    // Create the adapter with the real factory - Purpose: No network is reached
    let storage = CloudStorage::cloud_storage_new(Box::new(degradation_triage_tree::cloud_storage::EnvironmentStoreFactory)).unwrap();
    // Pick an absent platform - Purpose: By what is built
    let location = if cfg!(not(feature = "google_cloud")) { "gs://b/o" } else if cfg!(not(feature = "amazon_web_services")) { "s3://b/o" } else { "abfss://c/o" };
    // Check - Purpose: The feature is named
    assert!(storage.storage_adapter_read_bytes(location, 10).unwrap_err().message.contains("needs the feature"));
}
