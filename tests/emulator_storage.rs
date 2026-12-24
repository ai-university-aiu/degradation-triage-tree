// Build these tests only with a cloud feature - Purpose: The default build has no cloud code
#![cfg(feature = "cloud_storage")]
// Allow unused helpers - Purpose: Each platform feature uses a different set
#![allow(dead_code)]
// Import the writer trait - Purpose: Feed request bodies to curl
use std::io::Write;
// Import running programs - Purpose: Run curl and the real program
use std::process::{Command, Stdio};

// Define a function called emulator_ready with a name and a port - Purpose: Skip with a plain note unless asked for and running, so a silent pass cannot hide that nothing ran
fn emulator_ready(name: &str, port: u16) -> bool {
    // Read the switch - Purpose: Only the value 1 turns the tests on
    let asked = std::env::var("EMULATOR_TESTS").is_ok_and(|value| value == "1");
    // Conditional block: not asked - Purpose: Say so
    if !asked { println!("SKIPPED {name}: set EMULATOR_TESTS=1 to run against the local emulator"); return false; }
    // Require the emulator when asked - Purpose: An asked-for test must not pass without running
    assert!(std::net::TcpStream::connect(("127.0.0.1", port)).is_ok(), "{name}: nothing answers on port {port}");
    // Return ready - Purpose: Run the test
    true
}

// Define a function called http with a method, a url, headers and a body - Purpose: One small request to a local emulator
fn http(method: &str, url: &str, headers: &[String], body: &[u8]) -> (u16, String) {
    // Refuse anything that is not this computer - Purpose: No real cloud can be reached from here
    assert!(url.starts_with("http://127.0.0.1:"), "only local emulators");
    // Build the arguments - Purpose: Silent, with the status code on the last line
    let mut arguments: Vec<String> = ["-s", "-m", "60", "-w", "\n%{http_code}", "-X", method, "--data-binary", "@-", url].map(String::from).to_vec();
    // Loop block: add the headers - Purpose: Content type and signatures
    for header in headers { arguments.extend(["-H".to_string(), header.clone()]); }
    // Start curl - Purpose: The body arrives on standard input
    let mut child = Command::new("curl").args(&arguments).stdin(Stdio::piped()).stdout(Stdio::piped()).spawn().expect("curl is required");
    // Send the body - Purpose: Then close the input
    child.stdin.take().unwrap().write_all(body).unwrap();
    // Read the answer - Purpose: Collect it
    let text = String::from_utf8_lossy(&child.wait_with_output().unwrap().stdout).into_owned();
    // Split off the status - Purpose: The last line
    let (answer, code) = text.rsplit_once('\n').unwrap();
    // Return both - Purpose: Zero means no answer
    (code.parse().unwrap_or(0), answer.to_string())
}

// Define a function called program with environment pairs and arguments - Purpose: Run the real program with only the emulator settings, so no real credential can be picked up
fn program(environment: &[(&str, &str)], arguments: &[&str]) -> (i32, String, String) {
    // Run with a cleared environment - Purpose: Nothing from the person's settings
    let output = Command::new(env!("CARGO_BIN_EXE_degradation_triage_tree")).env_clear().envs(environment.iter().copied()).args(arguments).output().unwrap();
    // Return code and streams - Purpose: Assert on them
    (output.status.code().unwrap(), String::from_utf8_lossy(&output.stdout).into_owned(), String::from_utf8_lossy(&output.stderr).into_owned())
}

// Define a function called facts_text - Purpose: A facts file with a schema change, observed shortly before the fixed evaluation time
fn facts_text() -> String { r#"{"schema_version":"1","model_name":"loan_model","facts":{"schema_changed":{"value":true,"observed_at":"2026-12-23T09:00:00Z","source":"test"}}}"#.to_string() }

// Define a function called unique with a platform - Purpose: A container name that belongs only to this tool and run
fn unique(platform: &str) -> String { format!("degradation-triage-tree-{platform}-{}", std::process::id()) }

// Define a function called arguments_for with a root - Purpose: The evaluate command over three addresses
fn arguments_for(facts: &str, rules: &str) -> Vec<String> { ["evaluate", "--facts", facts, "--rules", rules, "--as_of", "2026-12-24T00:00:00Z"].map(String::from).to_vec() }

// Define a function called check_round_trip with environment pairs and an address root - Purpose: The real program reads both inputs, writes the report, reads it back and matches the local run; a missing and an oversized object are refused
fn check_round_trip(environment: &[(&str, &str)], root: &str) {
    // Name the objects - Purpose: Inputs and output
    let (rules, facts, out) = (format!("{root}/rules.json"), format!("{root}/facts.json"), format!("{root}/report.json"));
    // Borrow the arguments - Purpose: Strings to slices
    let arguments = arguments_for(&facts, &rules);
    // Borrow them - Purpose: The program takes slices
    let borrowed: Vec<&str> = arguments.iter().map(String::as_str).collect();
    // Run to the screen - Purpose: The report from cloud inputs
    let (code, screen, error) = program(environment, &borrowed);
    // Check - Purpose: The planted cause, at standing one with nothing else known
    assert!(code == 0 && screen.contains("\"verdict\":\"single_cause\""), "{root}: {code} {error}");
    // Make a local folder with the same inputs - Purpose: The baseline to compare with
    let folder = std::env::temp_dir().join(unique("local"));
    // Create it - Purpose: Holds two files
    std::fs::create_dir_all(&folder).unwrap();
    // Write the facts - Purpose: The same text that was seeded
    std::fs::write(folder.join("facts.json"), facts_text()).unwrap();
    // Run on local files - Purpose: Same evaluation time
    let local = arguments_for(folder.join("facts.json").to_str().unwrap(), concat!(env!("CARGO_MANIFEST_DIR"), "/default_rules/default_rules.json"));
    // Check the two reports - Purpose: Byte for byte the same
    assert_eq!(program(&[], &local.iter().map(String::as_str).collect::<Vec<_>>()).1, screen, "{root}");
    // Remove the local folder - Purpose: Leave nothing behind
    std::fs::remove_dir_all(&folder).unwrap();
    // Run writing to the cloud - Purpose: The write path
    let (code, _, error) = program(environment, &[&borrowed[..], &["--out", &out]].concat());
    // Check - Purpose: Written
    assert_eq!(code, 0, "{root}: {error}");
    // Read the written report back as rules - Purpose: It is JSON that is not a rules file, so reading it proves it arrived
    let (code, _, error) = program(environment, &["validate_rules", "--rules", &out]);
    // Check - Purpose: Read and judged invalid
    assert!(code == 2 && error.is_empty(), "{root}: {code} {error}");
    // Ask for a missing object - Purpose: Unreadable
    assert_eq!(program(environment, &["validate_rules", "--rules", &format!("{root}/absent.json")]).0, 3, "{root}");
}

// Apply the attribute below to the next item - Purpose: Only with the Amazon feature
#[cfg(feature = "amazon_web_services")]
// Mark as a test - Purpose: Run under the test harness
#[test]
// Define the test - Purpose: The Amazon adapter against moto
fn test_amazon_against_moto() {
    // Conditional block: skip unless ready - Purpose: Local emulator only
    if !emulator_ready("amazon", 5001) { return; }
    // Create the bucket - Purpose: Unique to this tool
    let (bucket, base) = (unique("amazon"), "http://127.0.0.1:5001");
    // Send the request - Purpose: moto accepts it unsigned
    assert_eq!(http("PUT", &format!("{base}/{bucket}"), &[], b"").0, 200);
    // Point the program at the emulator with dummy keys - Purpose: Never a real cloud
    let environment = [("AWS_ENDPOINT", base), ("AWS_ALLOW_HTTP", "true"), ("AWS_REGION", "us-east-1"), ("AWS_ACCESS_KEY_ID", "dummy"), ("AWS_SECRET_ACCESS_KEY", "dummy")];
    // Seed the inputs - Purpose: Through the emulator's own interface
    for (name, text) in [("rules.json", include_str!("../default_rules/default_rules.json").to_string()), ("facts.json", facts_text()), ("big.json", " ".repeat(1_048_577))] {
        // Put one object - Purpose: Seed
        assert_eq!(http("PUT", &format!("{base}/{bucket}/{name}"), &["content-type: application/octet-stream".to_string()], text.as_bytes()).0, 200);
    }
    // Run the checks - Purpose: Read, write, missing
    check_round_trip(&environment, &format!("s3://{bucket}"));
    // Check the oversized object - Purpose: Exit two
    assert_eq!(program(&environment, &["validate_rules", "--rules", &format!("s3://{bucket}/big.json")]).0, 2);
    // Loop block: remove the objects and the bucket - Purpose: Leave the shared emulator clean
    for name in ["rules.json", "facts.json", "big.json", "report.json", ""] { http("DELETE", &format!("{base}/{bucket}/{name}"), &[], b""); }
}

// Define the constant called AZURE_KEY - Purpose: The public development key of the Azurite emulator, published by Microsoft, never a real secret
const AZURE_KEY: &str = "Eby8vdM02xNOcqFlqUwJPLlmEtlCDXJ1OUzFT50uSRZ6IFsuFq2UVErCz4I6tq/K1SZFPTOtr/KBHBeksoGMGw==";

// Define a function called azure_container with a method and a container - Purpose: Create or delete an Azurite container with a signed request
fn azure_container(method: &str, container: &str) -> u16 {
    // Import the hash and the encoding - Purpose: The request signature is HMAC over SHA-256
    use base64::{Engine, engine::general_purpose::STANDARD};
    // Import the digest - Purpose: SHA-256
    use sha2::{Digest, Sha256};
    // Read the date - Purpose: It is part of the signed text
    let date = String::from_utf8(Command::new("date").args(["-u", "+%a, %d %b %Y %H:%M:%S GMT"]).env("LC_ALL", "C").output().unwrap().stdout).unwrap().trim().to_string();
    // Build the signed text - Purpose: Eleven empty standard headers, the two service headers and the resource
    let text = format!("{method}\n{}x-ms-date:{date}\nx-ms-version:2021-08-06\n/devstoreaccount1/devstoreaccount1/{container}\nrestype:container", "\n".repeat(11));
    // Prepare the padded key - Purpose: One hash block
    let mut key = STANDARD.decode(AZURE_KEY).unwrap();
    // Pad it - Purpose: Sixty-four bytes
    key.resize(64, 0);
    // Hash with the inner pad - Purpose: First pass
    let inner = Sha256::digest(key.iter().map(|byte| byte ^ 0x36).chain(text.bytes()).collect::<Vec<u8>>());
    // Hash with the outer pad - Purpose: Second pass
    let signature = STANDARD.encode(Sha256::digest(key.iter().map(|byte| byte ^ 0x5c).chain(inner.iter().copied()).collect::<Vec<u8>>()));
    // Send the request - Purpose: The empty content type keeps the signed text true
    http(method, &format!("http://127.0.0.1:10000/devstoreaccount1/{container}?restype=container"), &[format!("x-ms-date: {date}"), "x-ms-version: 2021-08-06".into(), "Content-Type:".into(), format!("Authorization: SharedKey devstoreaccount1:{signature}")], b"").0
}

// Apply the attribute below to the next item - Purpose: Only with the Azure feature
#[cfg(feature = "microsoft_azure")]
// Mark as a test - Purpose: Run under the test harness
#[test]
// Define the test - Purpose: The Azure adapter against Azurite
fn test_azure_against_azurite() {
    // Conditional block: skip unless ready - Purpose: Local emulator only
    if !emulator_ready("azure", 10000) { return; }
    // Create the container - Purpose: Unique to this tool
    let container = unique("azure");
    // Send it - Purpose: Created
    assert_eq!(azure_container("PUT", &container), 201);
    // Use the standard emulator switch - Purpose: The public development account
    let environment = [("AZURE_STORAGE_USE_EMULATOR", "true")];
    // Seed through the program itself - Purpose: validate_rules can write its report, and the inputs are written by the adapter
    let storage = degradation_triage_tree::cloud_storage::CloudStorage::cloud_storage_new(Box::new(AzuriteFactory)).unwrap();
    // Loop block: write the inputs - Purpose: Seed
    for (name, text) in [("rules.json", include_str!("../default_rules/default_rules.json").to_string()), ("facts.json", facts_text())] {
        // Write one - Purpose: Through the adapter
        degradation_triage_tree::storage_adapter::StorageAdapter::storage_adapter_write_bytes(&storage, &format!("abfss://{container}/{name}"), text.as_bytes()).unwrap();
    }
    // Run the checks - Purpose: Read, write, missing
    check_round_trip(&environment, &format!("abfss://{container}"));
    // Remove the container and its objects - Purpose: Clean up
    assert_eq!(azure_container("DELETE", &container), 202);
}

// Apply the attribute below to the next item - Purpose: Only with the Azure feature
#[cfg(feature = "microsoft_azure")]
// Define the structure called AzuriteFactory - Purpose: Open real Azure stores pointed at the emulator
struct AzuriteFactory;

// Apply the attribute below to the next item - Purpose: Only with the Azure feature
#[cfg(feature = "microsoft_azure")]
// Implement the factory - Purpose: The builder's emulator switch and nothing from the environment
impl degradation_triage_tree::cloud_storage::CloudStoreFactory for AzuriteFactory {
    // Define opening - Purpose: One store for the container
    fn cloud_storage_open_store(&self, location: &degradation_triage_tree::location::Location) -> degradation_triage_tree::error_model::Outcome<std::sync::Arc<dyn object_store::ObjectStore>> {
        // Build from a fresh builder - Purpose: Emulator only
        degradation_triage_tree::platform_microsoft_azure::platform_microsoft_azure_open(object_store::azure::MicrosoftAzureBuilder::new().with_use_emulator(true), &location.container, "")
    }
}

// Apply the attribute below to the next item - Purpose: Only with the Google feature
#[cfg(feature = "google_cloud")]
// Define a function called google_setup with a port, a bucket - Purpose: Create a bucket and put the two inputs through the emulator's JSON interface
fn google_setup(port: u16, bucket: &str) {
    // Name the base - Purpose: Local only
    let base = format!("http://127.0.0.1:{port}");
    // Create the bucket - Purpose: Unique to this tool
    assert_eq!(http("POST", &format!("{base}/storage/v1/b"), &["content-type: application/json".to_string()], format!("{{\"name\":\"{bucket}\"}}").as_bytes()).0, 200);
    // Loop block: put the inputs - Purpose: Seed
    for (name, text) in [("rules.json", include_str!("../default_rules/default_rules.json").to_string()), ("facts.json", facts_text())] {
        // Upload one - Purpose: Media upload
        assert_eq!(http("POST", &format!("{base}/upload/storage/v1/b/{bucket}/o?uploadType=media&name={name}"), &["content-type: application/octet-stream".to_string()], text.as_bytes()).0, 200);
    }
}

// Apply the attribute below to the next item - Purpose: Only with the Google feature
#[cfg(feature = "google_cloud")]
// Define a function called google_purge with a port and a bucket - Purpose: Remove what the test made
fn google_purge(port: u16, bucket: &str) {
    // Loop block: delete the objects - Purpose: A filled bucket cannot be removed
    for name in ["rules.json", "facts.json", "report.json"] { http("DELETE", &format!("http://127.0.0.1:{port}/storage/v1/b/{bucket}/o/{name}"), &[], b""); }
    // Delete the bucket - Purpose: Clean up
    http("DELETE", &format!("http://127.0.0.1:{port}/storage/v1/b/{bucket}"), &[], b"");
}

// Apply the attribute below to the next item - Purpose: Only with the Google feature
#[cfg(feature = "google_cloud")]
// Mark as a test - Purpose: Run under the test harness
#[test]
// Define the test - Purpose: Reading against fake-gcs-server, which refuses the client's upload style, so the write is expected to fail honestly
fn test_google_reading_against_fake_gcs_server() {
    // Conditional block: skip unless ready - Purpose: Local emulator only
    if !emulator_ready("google", 4443) { return; }
    // Set up - Purpose: Bucket and inputs
    let bucket = unique("google");
    // Seed - Purpose: Through the JSON interface
    google_setup(4443, &bucket);
    // Run the program - Purpose: Read both inputs from gs addresses
    let arguments = arguments_for(&format!("gs://{bucket}/facts.json"), &format!("gs://{bucket}/rules.json"));
    // Borrow - Purpose: Slices
    let borrowed: Vec<&str> = arguments.iter().map(String::as_str).collect();
    // Set the standard emulator variable - Purpose: Nothing else
    let environment = [("STORAGE_EMULATOR_HOST", "127.0.0.1:4443")];
    // Check reading - Purpose: The planted cause
    let (code, output, error) = program(&environment, &borrowed);
    // Assert - Purpose: Read worked
    assert!(code == 0 && output.contains("single_cause"), "{code} {error}");
    // Check the write is reported as failed, never as done - Purpose: A known limit of this emulator
    assert_eq!(program(&environment, &[&borrowed[..], &["--out", &format!("gs://{bucket}/report.json")]].concat()).0, 3);
    // Clean up - Purpose: Leave the emulator as found
    google_purge(4443, &bucket);
}

// Apply the attribute below to the next item - Purpose: Only with the Google feature
#[cfg(feature = "google_cloud")]
// Mark as a test - Purpose: Run under the test harness
#[test]
// Define the test - Purpose: Writing against storage-testbench, proved by reading back through its JSON interface; its answers lack headers the client needs, so the program reports exit code three
fn test_google_writing_against_testbench() {
    // Conditional block: skip unless ready - Purpose: Local emulator only
    if !emulator_ready("testbench", 9000) { return; }
    // Set up - Purpose: Bucket only is needed for the write
    let bucket = unique("testbench");
    // Seed - Purpose: The bucket
    google_setup(9000, &bucket);
    // Validate the local shipped rules and write the report to the testbench - Purpose: The write path alone
    let (code, _, error) = program(&[("STORAGE_EMULATOR_HOST", "127.0.0.1:9000")], &["validate_rules", "--rules", concat!(env!("CARGO_MANIFEST_DIR"), "/default_rules/default_rules.json"), "--out", &format!("gs://{bucket}/report.json")]);
    // Read back independently - Purpose: Did the bytes arrive
    let (status, stored) = http("GET", &format!("http://127.0.0.1:9000/storage/v1/b/{bucket}/o/report.json?alt=media"), &[], b"");
    // Check - Purpose: The bytes arrived although the program could not confirm it
    assert!(status == 200 && stored.contains("\"valid\":true") && code == 3, "{code} {status} {error}");
    // Clean up - Purpose: Leave the emulator as found
    google_purge(9000, &bucket);
}
