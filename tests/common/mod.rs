// Allow unused helpers - Purpose: Each test program uses only some of them
#![allow(dead_code)]
// Import the clock types - Purpose: Every test fixes the current time
use degradation_triage_tree::clock::{Clock, FixedClock};
// Import the program entry - Purpose: Tests drive the real command line code
use degradation_triage_tree::command_line::command_line_run;
// Import the error types - Purpose: The fake storage fails the way a real one does
use degradation_triage_tree::error_model::{Outcome, error_model_unreadable};
// Import the storage trait - Purpose: The fake implements the real door
use degradation_triage_tree::storage_adapter::StorageAdapter;
// Import JSON values - Purpose: Documents are built in code
use serde_json::{Value, json};
// Import interior mutability - Purpose: The fake records calls and writes
use std::cell::RefCell;
// Import ordered maps - Purpose: Hold the fake files
use std::collections::BTreeMap;

// Define the constant called NOW - Purpose: One evaluation time shared by the tests
pub const NOW: &str = "2026-12-24T00:00:00Z";

// Define the structure called MemoryStorage - Purpose: A stand-in storage that records every call
#[derive(Default)]
// Name the fake store type - Purpose: Holds files, calls and a failure switch
pub struct MemoryStorage {
    // Field holding the files - Purpose: Contents by location
    pub files: RefCell<BTreeMap<String, Vec<u8>>>,
    // Field holding the reads - Purpose: Tests count what was read
    pub reads: RefCell<Vec<String>>,
    // Field holding the writes - Purpose: Tests see what was written
    pub writes: RefCell<Vec<String>>,
    // Field holding the write switch - Purpose: Simulate a store that refuses writes
    pub refuse_writes: bool,
}

// Implement the storage trait - Purpose: The program cannot tell this from a real store
impl StorageAdapter for MemoryStorage {
    // Define reading - Purpose: Record the call and answer from memory
    fn storage_adapter_read_bytes(&self, location: &str, _limit: usize) -> Outcome<Vec<u8>> {
        // Record the read - Purpose: Count reads
        self.reads.borrow_mut().push(location.to_string());
        // Return the file or the failure - Purpose: A missing file is unreadable
        self.files.borrow().get(location).cloned().ok_or_else(|| error_model_unreadable("no such file"))
    }
    // Define writing - Purpose: Record the call and keep the bytes
    fn storage_adapter_write_bytes(&self, location: &str, bytes: &[u8]) -> Outcome<()> {
        // Conditional block: refuse when asked - Purpose: Exercise the failed write path
        if self.refuse_writes { return Err(error_model_unreadable("write refused")); }
        // Record the write - Purpose: Tests inspect it
        self.writes.borrow_mut().push(location.to_string());
        // Keep the bytes - Purpose: Tests read them back
        self.files.borrow_mut().insert(location.to_string(), bytes.to_vec());
        // Return success - Purpose: The write worked
        Ok(())
    }
}

// Define a function called memory with rules and facts - Purpose: A store holding the two usual input files
pub fn memory(rules: &Value, facts: &Value) -> MemoryStorage {
    // Create the store - Purpose: Start empty
    let storage = MemoryStorage::default();
    // Add the rules - Purpose: First input
    storage.files.borrow_mut().insert("rules.json".into(), rules.to_string().into_bytes());
    // Add the facts - Purpose: Second input
    storage.files.borrow_mut().insert("facts.json".into(), facts.to_string().into_bytes());
    // Return the store - Purpose: Hand it to the test
    storage
}

// Define a function called default_rules - Purpose: The shipped rules file as a value
pub fn default_rules() -> Value { serde_json::from_str(include_str!("../../default_rules/default_rules.json")).unwrap() }

// Define a function called fact with a value - Purpose: One fact observed shortly before the evaluation time
pub fn fact(value: Value) -> Value { json!({"value": value, "observed_at": "2026-12-23T09:00:00Z", "source": "test"}) }

// Define a function called facts with name and value pairs - Purpose: A facts file
pub fn facts(pairs: &[(&str, Value)]) -> Value {
    // Build the fact entries - Purpose: One per pair
    let entries: serde_json::Map<String, Value> = pairs.iter().map(|(name, value)| (name.to_string(), fact(value.clone()))).collect();
    // Return the document - Purpose: The whole file
    json!({"schema_version": "1", "model_name": "loan_model", "facts": entries})
}

// Define a function called healthy - Purpose: Every standard fact in its calm state
pub fn healthy() -> Vec<(&'static str, Value)> {
    // Return the calm facts - Purpose: Tests change one or two of them
    vec![("code_changed", json!(false)), ("schema_changed", json!(false)), ("input_shift_flag", json!(false)), ("label_relationship_shift_flag", json!(false)), ("golden_set_ok", json!(true)), ("retrain_age_days", json!(30)), ("model_influenced_share_previous", json!(0.2)), ("model_influenced_share_current", json!(0.2))]
}

// Define a function called healthy_with changes - Purpose: A facts file that differs from healthy in the named facts
pub fn healthy_with(changes: &[(&str, Value)]) -> Value {
    // Start from calm - Purpose: Base facts
    let mut pairs = healthy();
    // Loop block: apply each change - Purpose: Replace or add the fact
    for (name, value) in changes {
        // Remove the old entry - Purpose: No duplicate names
        pairs.retain(|(existing, _)| existing != name);
        // Add the new entry - Purpose: A null value means leave the fact out
        if !value.is_null() { pairs.push((Box::leak(name.to_string().into_boxed_str()), value.clone())); }
    }
    // Return the document - Purpose: The changed file
    facts(&pairs)
}

// Define the structure called Run - Purpose: What one command produced
pub struct Run { pub code: i32, pub output: String, pub error: String }

// Define a function called run_with a storage, a clock and arguments - Purpose: Run one command against stand-ins
pub fn run_with(storage: &dyn StorageAdapter, clock: &dyn Clock, arguments: &[&str]) -> Run {
    // Build the argument list - Purpose: The program name comes first
    let all: Vec<String> = std::iter::once("degradation_triage_tree").chain(arguments.iter().copied()).map(String::from).collect();
    // Create the capture buffers - Purpose: Stand-in streams
    let (mut output, mut error) = (Vec::new(), Vec::new());
    // Run the command - Purpose: The real entry point
    let code = command_line_run(&all, storage, clock, &mut output, &mut error);
    // Return the result - Purpose: Text is easy to assert on
    Run { code, output: String::from_utf8(output).unwrap(), error: String::from_utf8(error).unwrap() }
}

// Define a function called run with a storage and arguments - Purpose: The usual fixed clock
pub fn run(storage: &dyn StorageAdapter, arguments: &[&str]) -> Run { run_with(storage, &FixedClock::clock_fixed(NOW), arguments) }

// Define a function called evaluate with rules and facts - Purpose: The most common command, returning the code and the report
pub fn evaluate(rules: &Value, facts: &Value) -> (i32, Value) {
    // Run the command - Purpose: Fixed evaluation time
    let result = run(&memory(rules, facts), &["evaluate", "--facts", "facts.json", "--rules", "rules.json"]);
    // Return code and report - Purpose: An error run has no report
    (result.code, serde_json::from_str(&result.output).unwrap_or(Value::Null))
}

// Define a function called causes with a report - Purpose: The ranked cause names in order
pub fn causes(report: &Value) -> Vec<String> { report["ranked"].as_array().unwrap().iter().map(|item| item["cause_class"].as_str().unwrap().to_string()).collect() }
