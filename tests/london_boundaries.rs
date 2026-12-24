// Declare the shared helpers - Purpose: Reuse the stand-ins and builders
mod common;
// Import the helpers - Purpose: Build documents and run commands
use common::*;
// Import the clock trait - Purpose: A counting clock implements it
use degradation_triage_tree::clock::{Clock, FixedClock};
// Import the error types - Purpose: A panicking store has this signature
use degradation_triage_tree::error_model::Outcome;
// Import the storage trait - Purpose: A panicking store implements it
use degradation_triage_tree::storage_adapter::StorageAdapter;
// Import JSON values - Purpose: Build inputs
use serde_json::{Value, json};
// Import the date type - Purpose: The clock returns it
use time::OffsetDateTime;
// Import a cell - Purpose: Count clock calls
use std::cell::Cell;

// Define the structure called CountingClock - Purpose: A stand-in that records how often time was asked
struct CountingClock { calls: Cell<u32> }

// Implement the clock trait - Purpose: Count and answer
impl Clock for CountingClock {
    // Define now - Purpose: One more call, fixed answer
    fn clock_now(&self) -> OffsetDateTime { self.calls.set(self.calls.get() + 1); FixedClock::clock_fixed(NOW).clock_now() }
}

// Define the structure called PanickingStorage - Purpose: A store with a programming defect
struct PanickingStorage;

// Implement the storage trait - Purpose: Fail the way no error path expects
impl StorageAdapter for PanickingStorage {
    // Define reading - Purpose: Panic
    fn storage_adapter_read_bytes(&self, _location: &str, _limit: usize) -> Outcome<Vec<u8>> { panic!("planted defect") }
    // Define writing - Purpose: Never reached
    fn storage_adapter_write_bytes(&self, _location: &str, _bytes: &[u8]) -> Outcome<()> { Ok(()) }
}

// Define the constant called EVALUATE - Purpose: The usual arguments
const EVALUATE: [&str; 5] = ["evaluate", "--facts", "facts.json", "--rules", "rules.json"];

// Mark as a test - Purpose: Run under the test harness
#[test]
// Define the test - Purpose: Each input is read once
fn test_evaluate_reads_each_location_once_through_storage() {
    // Run - Purpose: Against the recording store
    let storage = memory(&default_rules(), &healthy_with(&[]));
    // Evaluate - Purpose: Record reads
    run(&storage, &EVALUATE);
    // Check the calls - Purpose: Rules then facts, nothing written
    assert_eq!((storage.reads.borrow().clone(), storage.writes.borrow().len()), (vec!["rules.json".to_string(), "facts.json".to_string()], 0));
}

// Mark as a test - Purpose: Run under the test harness
#[test]
// Define the test - Purpose: The clock is consulted only when no time was given
fn test_evaluate_asks_clock_only_without_as_of() {
    // Create the stand-ins - Purpose: Count calls
    let (storage, clock) = (memory(&default_rules(), &healthy_with(&[])), CountingClock { calls: Cell::new(0) });
    // Run with a time given - Purpose: No call expected
    let given = run_with(&storage, &clock, &[&EVALUATE[..], &["--as_of", "2026-12-23T12:00:00+01:00"]].concat());
    // Check - Purpose: Not asked, and recorded in universal time
    assert_eq!((clock.calls.get(), given.output.contains("\"as_of\":\"2026-12-23T11:00:00Z\"")), (0, true));
    // Run without - Purpose: One call expected
    run_with(&storage, &clock, &EVALUATE);
    // Check - Purpose: Asked once
    assert_eq!(clock.calls.get(), 1);
}

// Mark as a test - Purpose: Run under the test harness
#[test]
// Define the test - Purpose: A missing input is unreadable
fn test_unreadable_location_gives_exit_code_three() {
    // Run with a missing facts file - Purpose: Only rules exist
    let result = run(&memory(&default_rules(), &json!({})), &["evaluate", "--facts", "nowhere.json", "--rules", "rules.json"]);
    // Check - Purpose: Error document on the error stream
    assert_eq!((result.code, serde_json::from_str::<Value>(&result.error).unwrap()["error_code"].clone()), (3, json!("unreadable_location_error")));
}

// Mark as a test - Purpose: Run under the test harness
#[test]
// Define the test - Purpose: A failed write is not a success
fn test_failed_write_gives_exit_code_three() {
    // Make a store that refuses writes - Purpose: Simulate it
    let mut storage = memory(&default_rules(), &healthy_with(&[("schema_changed", json!(true))]));
    // Switch writes off - Purpose: The failure under test
    storage.refuse_writes = true;
    // Check - Purpose: Exit three
    assert_eq!(run(&storage, &[&EVALUATE[..], &["--out", "report.json"]].concat()).code, 3);
}

// Mark as a test - Purpose: Run under the test harness
#[test]
// Define the test - Purpose: Changed rules fail the gate and produce no report
fn test_hash_mismatch_writes_no_report() {
    // Run with a wrong expected hash - Purpose: Gate fails
    let storage = memory(&default_rules(), &healthy_with(&[("schema_changed", json!(true))]));
    // Run - Purpose: Ask for a written report
    let result = run(&storage, &[&EVALUATE[..], &["--expected_rules_hash", "00", "--out", "report.json"]].concat());
    // Check - Purpose: Exit one, nothing written
    assert_eq!((result.code, storage.writes.borrow().len(), result.error.contains("rules_hash_mismatch")), (1, 0, true));
    // Learn the right hash - Purpose: From the validation report
    let valid = run(&storage, &["validate_rules", "--rules", "rules.json"]);
    // Parse it - Purpose: Read the hash
    let hash = serde_json::from_str::<Value>(&valid.output).unwrap()["rules_hash"].as_str().unwrap().to_string();
    // Check the right hash passes - Purpose: The gate opens
    assert_eq!(run(&storage, &[&EVALUATE[..], &["--expected_rules_hash", &hash]].concat()).code, 0);
}

// Mark as a test - Purpose: Run under the test harness
#[test]
// Define the test - Purpose: Bad rules are reported before facts are judged
fn test_invalid_rules_stop_before_facts_are_judged() {
    // Run with invalid rules and invalid facts - Purpose: Only the rules are named
    let result = run(&memory(&json!({"schema_version": "1"}), &json!({"nonsense": 1})), &EVALUATE);
    // Check - Purpose: Exit two about rules
    assert_eq!((result.code, result.error.contains("rules file"), result.error.contains("nonsense")), (2, true, false));
}

// Mark as a test - Purpose: Run under the test harness
#[test]
// Define the test - Purpose: A defect is reported as an internal error
fn test_internal_failure_gives_exit_code_four() {
    // Run against the defective store - Purpose: It panics
    let result = run(&PanickingStorage, &EVALUATE);
    // Check - Purpose: Exit four with an error document
    assert_eq!((result.code, result.error.contains("internal_error")), (4, true));
}

// Mark as a test - Purpose: Run under the test harness
#[test]
// Define the test - Purpose: An output location may not replace an input
fn test_out_may_not_name_an_input() {
    // Run writing over the facts - Purpose: Refused
    let storage = memory(&default_rules(), &healthy_with(&[]));
    // Run - Purpose: Same location twice
    let result = run(&storage, &[&EVALUATE[..], &["--out", "facts.json"]].concat());
    // Check - Purpose: Exit two and nothing written
    assert_eq!((result.code, storage.writes.borrow().len()), (2, 0));
}

// Mark as a test - Purpose: Run under the test harness
#[test]
// Define the test - Purpose: The short and long Azure forms can name one object, so neither may overwrite the other
fn test_out_may_not_name_an_input_by_another_azure_spelling() {
    // Create the store - Purpose: Inputs under the long form
    let storage = memory(&default_rules(), &healthy_with(&[]));
    // Copy the facts to a long address - Purpose: The input
    let facts = storage.files.borrow()["facts.json"].clone();
    // Keep it - Purpose: In the fake store
    storage.files.borrow_mut().insert("abfss://box@account.dfs.core.windows.net/facts.json".into(), facts);
    // Run writing to the short form - Purpose: Same object
    let result = run(&storage, &["evaluate", "--facts", "abfss://box@account.dfs.core.windows.net/facts.json", "--rules", "rules.json", "--out", "abfss://box/facts.json"]);
    // Check - Purpose: Refused
    assert_eq!((result.code, storage.writes.borrow().len()), (2, 0));
}
