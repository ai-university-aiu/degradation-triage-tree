// Import the clock - Purpose: Cases carry their own evaluation time
use degradation_triage_tree::clock::FixedClock;
// Import the program entry - Purpose: Replay each case through the real command line code
use degradation_triage_tree::command_line::command_line_run;
// Import the local storage - Purpose: Cases read committed files
use degradation_triage_tree::storage_adapter::LocalStorage;

// Define the constant called PLANTED - Purpose: The expected answer of each planted case, written by hand from the Refinement document and independent of the recorded bytes
const PLANTED: [(&str, &str, &str, i32); 9] = [
    // Plant case_schema_changed - Purpose: Expect the verdict single_cause
    ("case_schema_changed", "single_cause", "training_serving_skew", 0),
    // Plant case_behaviour_shift - Purpose: Expect the verdict single_cause
    ("case_behaviour_shift", "single_cause", "concept_drift", 0),
    // Plant case_inputs_shifted_only - Purpose: Expect the verdict single_cause
    ("case_inputs_shifted_only", "single_cause", "data_drift", 0),
    // Plant case_feedback_and_concept_tie - Purpose: Expect the verdict ambiguous
    ("case_feedback_and_concept_tie", "ambiguous", "concept_drift", 1),
    // Plant case_labels_not_yet_arrived - Purpose: Expect the verdict incomplete
    ("case_labels_not_yet_arrived", "incomplete", "data_drift", 1),
    // Plant case_all_healthy - Purpose: Expect the verdict no_cause_found
    ("case_all_healthy", "no_cause_found", "", 1),
    // Plant case_stale_facts - Purpose: Expect the verdict incomplete
    ("case_stale_facts", "incomplete", "", 1),
    // Plant case_stale_model - Purpose: Expect the verdict single_cause
    ("case_stale_model", "single_cause", "stale_model", 0),
    // Plant case_code_changed_without_input_shift - Purpose: Expect the verdict single_cause
    ("case_code_changed_without_input_shift", "single_cause", "training_serving_skew", 0),
];

// Mark as a test - Purpose: Run under the test harness
#[test]
// Define the test - Purpose: Every case reproduces its recorded output byte for byte, and planted cases give the planted answer
fn test_conformance_suite_replays_byte_for_byte() {
    // List the case folders in sorted order - Purpose: Deterministic replay
    let mut cases: Vec<std::path::PathBuf> = std::fs::read_dir("conformance/cases").unwrap().map(|entry| entry.unwrap().path()).collect();
    // Sort them - Purpose: Stable order
    cases.sort();
    // Loop block: each case - Purpose: The whole suite
    for case in &cases {
        // Read the arguments, one per line - Purpose: The recorded command line
        let arguments: Vec<String> = std::iter::once("degradation_triage_tree".to_string()).chain(std::fs::read_to_string(case.join("arguments.txt")).unwrap().lines().map(String::from)).collect();
        // Read the expected bytes - Purpose: The recorded answer
        let expected = std::fs::read_to_string(case.join("expected_output.txt")).unwrap();
        // Read the expected code - Purpose: The recorded status
        let expected_code: i32 = std::fs::read_to_string(case.join("expected_exit_code.txt")).unwrap().trim().parse().unwrap();
        // Create the buffers - Purpose: Capture both streams
        let (mut output, mut error) = (Vec::new(), Vec::new());
        // Run - Purpose: The clock is not used because each timed case passes its time
        let code = command_line_run(&arguments, &LocalStorage, &FixedClock::clock_fixed("2000-01-01T00:00:00Z"), &mut output, &mut error);
        // Join the streams - Purpose: Error documents are recorded too
        output.extend(error);
        // Check - Purpose: Bytes and code
        assert_eq!((String::from_utf8(output).unwrap(), code), (expected, expected_code), "case {}", case.display());
    }
    // Loop block: each planted case - Purpose: The answers were decided before the program ran
    for (name, verdict, first_cause, code) in PLANTED {
        // Read the recorded report - Purpose: Already matched above
        let report: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(format!("conformance/cases/{name}/expected_output.txt")).unwrap()).unwrap();
        // Read the recorded code - Purpose: Compare
        let recorded: i32 = std::fs::read_to_string(format!("conformance/cases/{name}/expected_exit_code.txt")).unwrap().trim().parse().unwrap();
        // Check - Purpose: Planted answer
        assert_eq!((report["verdict"].as_str().unwrap(), report["ranked"][0]["cause_class"].as_str().unwrap_or(""), recorded), (verdict, first_cause, code), "{name}");
    }
}
