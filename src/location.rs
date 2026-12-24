// Import the error helper - Purpose: A bad address is an unreadable location
use crate::error_model::{Outcome, error_model_unreadable};

// Derive the usual traits - Purpose: Platforms are compared
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
// Define the platforms - Purpose: The four kinds of address
pub enum Platform { Local, GoogleCloud, AmazonWebServices, MicrosoftAzure }

// Derive the usual traits - Purpose: Tests print locations
#[derive(Debug, Clone, PartialEq, Eq)]
// Define the structure of a parsed location - Purpose: The parts a store needs
pub struct Location { pub platform: Platform, pub container: String, pub account: String, pub path: String }

// Define a function called location_parse with a text - Purpose: Tell the platform and split a cloud address, refusing what cannot be read safely
pub fn location_parse(text: &str) -> Outcome<Location> {
    // Conditional block: an empty text names nothing - Purpose: Refuse early
    if text.is_empty() { return Err(error_model_unreadable("an empty location was given")); }
    // Conditional block: no scheme means a local path - Purpose: Ordinary files
    let Some((scheme, rest)) = text.split_once("://") else { return Ok(Location { platform: Platform::Local, container: String::new(), account: String::new(), path: text.to_string() }) };
    // Choose the platform by scheme - Purpose: Only three schemes are known
    let platform = match scheme { "gs" => Platform::GoogleCloud, "s3" => Platform::AmazonWebServices, "abfss" => Platform::MicrosoftAzure, _ => return Err(error_model_unreadable(&format!("the location {text} uses a scheme this program does not know"))) };
    // Split the first part from the object path - Purpose: Container then object
    let (first, path) = rest.split_once('/').unwrap_or((rest, ""));
    // Split the Azure account from the container - Purpose: The long Azure form names both
    let (container, account) = match first.split_once('@') { Some((container, host)) if platform == Platform::MicrosoftAzure => (container, host.split('.').next().unwrap_or("")), _ => (first, "") };
    // Check for empty or dotted path parts - Purpose: No address may climb or be ambiguous
    let bad_part = path.split('/').any(|part| part.is_empty() || part == "." || part == "..");
    // Conditional block: a container and a clean object path are required - Purpose: Never guess
    if container.is_empty() || bad_part { return Err(error_model_unreadable(&format!("the location {text} does not name a container and a clean object path"))); }
    // Return the parts - Purpose: Hand them to the adapter
    Ok(Location { platform, container: container.to_string(), account: account.to_string(), path: path.to_string() })
}
