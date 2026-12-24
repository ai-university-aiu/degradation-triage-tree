// Declare the module for errors - Purpose: One error model with exit codes
pub mod error_model;
// Declare the module for the current time - Purpose: Tests can fix the time
pub mod clock;
// Declare the module for location forms - Purpose: Local, Google, Amazon and Azure addresses
pub mod location;
// Declare the module for storage - Purpose: The only door to files
pub mod storage_adapter;
// Declare the cloud module when asked - Purpose: The default build has no cloud code
#[cfg(feature = "cloud_storage")]
// Include the cloud module - Purpose: Only in cloud builds
pub mod cloud_storage;
// Declare the Google module when asked - Purpose: Only it names the Google client
#[cfg(feature = "google_cloud")]
// Include the Google module - Purpose: Only with its feature
pub mod platform_google_cloud;
// Declare the Amazon module when asked - Purpose: Only it names the Amazon client
#[cfg(feature = "amazon_web_services")]
// Include the Amazon module - Purpose: Only with its feature
pub mod platform_amazon_web_services;
// Declare the Azure module when asked - Purpose: Only it names the Azure client
#[cfg(feature = "microsoft_azure")]
// Include the Azure module - Purpose: Only with its feature
pub mod platform_microsoft_azure;
// Declare the strict parser - Purpose: Repeated keys are refused
pub mod strict_json;
// Declare document loading - Purpose: Size limit and parsing
pub mod document_reading;
// Declare hashing - Purpose: Canonical form and SHA-256
pub mod canonical_hashing;
// Declare the rules reader - Purpose: Owns the rules file format
pub mod rules_reading;
// Declare the facts reader - Purpose: Owns the facts file format and the age limit
pub mod facts_reading;
// Declare condition evaluation - Purpose: The three truth values
pub mod condition_evaluation;
// Declare the verdict - Purpose: The ordering policy
pub mod verdict_decision;
// Declare the writer - Purpose: JSON and text output
pub mod report_writing;
// Declare the text form - Purpose: Sentences printed from the JSON documents
pub mod report_text;
// Declare the command line - Purpose: Options, flow and exit codes
pub mod command_line;
