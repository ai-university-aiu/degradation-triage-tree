// Declare the shared helpers - Purpose: Reuse the stand-ins and builders
mod common;
// Import the helpers - Purpose: Build documents and run commands
use common::*;
// Import the local storage - Purpose: Check real files
use degradation_triage_tree::storage_adapter::{LocalStorage, StorageAdapter};
// Import JSON values - Purpose: Build inputs
use serde_json::{Value, json};

// Define a function called validate with a rules value - Purpose: Run validate_rules and return code and report
fn validate(rules: &Value) -> (i32, Value) {
    // Run - Purpose: The real command
    let result = run(&memory(rules, &json!({})), &["validate_rules", "--rules", "rules.json"]);
    // Return both - Purpose: Inspect problems
    (result.code, serde_json::from_str(&result.output).unwrap_or(Value::Null))
}

// Define a function called broken with a pointer and a value - Purpose: The default rules with one thing replaced
fn broken(pointer: &str, value: Value) -> Value {
    // Copy the rules - Purpose: Start valid
    let mut rules = default_rules();
    // Replace the target - Purpose: Plant one defect
    *rules.pointer_mut(pointer).unwrap() = value;
    // Return the broken file - Purpose: Hand it to the test
    rules
}

// Define a function called nested with a depth - Purpose: A condition that many levels deep
fn nested(depth: usize) -> Value { (1..depth).fold(json!({"fact": "a", "operator": "equals", "value": true}), |inner, _| json!({"not": inner})) }

// Define a function called defects - Purpose: One broken rules file for each problem name
fn defects() -> Vec<(&'static str, Value)> {
    // Return the table - Purpose: Problem name and file
    vec![
        // Plant a defect at /rules/1/rule_id - Purpose: Expect the problem repeated_rule_identifier
        ("repeated_rule_identifier", broken("/rules/1/rule_id", json!("schema_changed_first"))),
        // Plant a defect at /rules/0/cause_class - Purpose: Expect the problem unknown_cause_class
        ("unknown_cause_class", broken("/rules/0/cause_class", json!("nothing"))),
        // Plant a defect at /rules/0/standing - Purpose: Expect the problem invalid_standing
        ("invalid_standing", broken("/rules/0/standing", json!(0))),
        // Plant a defect at /rules/0/standing - Purpose: Expect the problem invalid_standing
        ("invalid_standing", broken("/rules/0/standing", json!(1.5))),
        // Plant a defect at /rules - Purpose: Expect the problem empty_list
        ("empty_list", broken("/rules", json!([]))),
        // Plant a defect at /cause_classes - Purpose: Expect the problem empty_list
        ("empty_list", broken("/cause_classes", json!([]))),
        // Plant a defect at /rules/1/condition/all_of - Purpose: Expect the problem empty_list
        ("empty_list", broken("/rules/1/condition/all_of", json!([]))),
        // Plant a defect at /cause_classes/1 - Purpose: Expect the problem repeated_cause_class
        ("repeated_cause_class", broken("/cause_classes/1", json!("training_serving_skew"))),
        // Plant a defect at /rules/0/condition/operator - Purpose: Expect the problem unknown_operator
        ("unknown_operator", broken("/rules/0/condition/operator", json!("roughly"))),
        // Plant a defect at /rules/6/condition/value - Purpose: Expect the problem value_type
        ("value_type", broken("/rules/6/condition/value", json!("old"))),
        // Plant a defect at /rules/0/condition/value - Purpose: Expect the problem value_type
        ("value_type", broken("/rules/0/condition/value", json!([1]))),
        // Plant a defect at /rules/0/condition - Purpose: Expect the problem nesting_too_deep
        ("nesting_too_deep", broken("/rules/0/condition", nested(33))),
        // Plant a defect at /rules/0/condition - Purpose: Expect the problem missing_field
        ("missing_field", broken("/rules/0/condition", json!({"fact": "a", "operator": "equals"}))),
        // Plant a defect at /rules/0/condition - Purpose: Expect the problem unknown_field
        ("unknown_field", broken("/rules/0/condition", json!({"not": nested(1), "fact": "a"}))),
        // Plant a defect at /rules/4/when_not_evaluable - Purpose: Expect the problem invalid_when_not_evaluable
        ("invalid_when_not_evaluable", broken("/rules/4/when_not_evaluable", json!("ignore"))),
        // Plant a defect at /maximum_fact_age_days - Purpose: Expect the problem invalid_maximum_fact_age
        ("invalid_maximum_fact_age", broken("/maximum_fact_age_days", json!(-1))),
        // Plant a defect at /schema_version - Purpose: Expect the problem unsupported_schema_version
        ("unsupported_schema_version", broken("/schema_version", json!("2"))),
        // Plant a defect at /rules/0/runbook_step - Purpose: Expect the problem wrong_type
        ("wrong_type", broken("/rules/0/runbook_step", json!(""))),
        // Plant a defect at /rules/0 - Purpose: Expect the problem wrong_type
        ("wrong_type", broken("/rules/0", json!(3))),
    ]
}

// Mark as a test - Purpose: Run under the test harness
#[test]
// Define the test - Purpose: Each broken rules file exits two and names the problem
fn test_each_rules_problem_is_named() {
    // Loop block: each planted defect - Purpose: The whole table
    for (name, rules) in defects() {
        // Validate - Purpose: Read the report
        let (code, report) = validate(&rules);
        // Check - Purpose: Named problem and invalid
        assert!(code == 2 && report["valid"] == false && report["problems"].as_array().unwrap().iter().any(|item| item["problem"] == name), "{name}: {report}");
    }
    // Check the deepest allowed file passes - Purpose: The edge from below
    assert_eq!(validate(&broken("/rules/0/condition", nested(32))).0, 0);
    // Check the shipped file passes - Purpose: It must be valid
    assert_eq!(validate(&default_rules()).0, 0);
}

// Define a function called schema with a name - Purpose: Compile one published schema
fn schema(name: &str) -> jsonschema::Validator {
    // Read the file - Purpose: The published text
    let text = std::fs::read_to_string(format!("schemas/{name}.schema.json")).unwrap();
    // Compile it - Purpose: A broken schema fails here
    jsonschema::validator_for(&serde_json::from_str(&text).unwrap()).unwrap()
}

// Mark as a test - Purpose: Run under the test harness
#[test]
// Define the test - Purpose: The published rules schema agrees with the program on every structural defect
fn test_rules_schema_agrees_with_the_program() {
    // Compile - Purpose: Once
    let rules_schema = schema("rules");
    // Check the valid files - Purpose: Accepted by both
    assert!(rules_schema.is_valid(&default_rules()) && rules_schema.is_valid(&broken("/rules/0/condition", nested(32))));
    // Loop block: each defect a schema can express - Purpose: Cross-references and depth cannot be written in a schema
    for (name, rules) in defects().into_iter().filter(|(name, _)| !["repeated_rule_identifier", "unknown_cause_class", "nesting_too_deep"].contains(name)) {
        // Check - Purpose: Refused by the schema too
        assert!(!rules_schema.is_valid(&rules), "{name}: {rules}");
    }
}

// Mark as a test - Purpose: Run under the test harness
#[test]
// Define the test - Purpose: Every output document matches its published schema
fn test_every_output_matches_its_schema() {
    // Build a run with all list kinds filled - Purpose: Ranked, not evaluable, used and rejected
    let mut facts = healthy_with(&[("input_shift_flag", json!(true)), ("retrain_age_days", Value::Null)]);
    // Make one fact stale - Purpose: A rejected entry
    facts["facts"]["golden_set_ok"]["observed_at"] = json!("2020-01-01T00:00:00Z");
    // Create the store - Purpose: Shared by the commands
    let storage = memory(&default_rules(), &facts);
    // Check the report, explanation and validation - Purpose: Three success documents
    for (name, arguments) in [("report", vec!["evaluate", "--facts", "facts.json", "--rules", "rules.json"]), ("explanation", vec!["explain", "--facts", "facts.json", "--rules", "rules.json", "--rule_id", "code_changed_and_golden_set_fails"]), ("validation", vec!["validate_rules", "--rules", "rules.json"])] {
        // Run - Purpose: Capture
        let result = run(&storage, &arguments);
        // Check - Purpose: Matches
        assert!(schema(name).is_valid(&serde_json::from_str(&result.output).unwrap()), "{name}: {}", result.output);
    }
    // Check an error document and the facts schema - Purpose: The remaining two
    let error = run(&storage, &["validate_rules", "--rules", "absent.json"]).error;
    // Check both - Purpose: Match
    assert!(schema("error").is_valid(&serde_json::from_str(&error).unwrap()) && schema("facts").is_valid(&facts));
}

// Mark as a test - Purpose: Run under the test harness
#[test]
// Define the test - Purpose: A facts file with a defect is refused with exit code two
fn test_bad_facts_files_are_refused() {
    // Loop block: each defect - Purpose: Structure, types and times
    for (pointer, value) in [("/facts/code_changed/value", json!(null)), ("/facts/code_changed/value", json!([true])), ("/facts/code_changed/observed_at", json!("yesterday")), ("/facts/code_changed/observed_at", json!("2026-12-23T09:00:00")), ("/facts/code_changed/observed_at", json!("0000-01-01T00:00:00+01:00")), ("/facts/code_changed/source", json!(7)), ("/facts/code_changed", json!({"value": true})), ("/model_name", json!("")), ("/schema_version", json!("9")), ("/facts", json!([]))] {
        // Start valid - Purpose: One defect at a time
        let mut facts = healthy_with(&[]);
        // Plant it - Purpose: Replace
        *facts.pointer_mut(pointer).unwrap() = value.clone();
        // Check - Purpose: Refused
        assert_eq!(evaluate(&default_rules(), &facts).0, 2, "{pointer} {value}");
    }
}

// Mark as a test - Purpose: Run under the test harness
#[test]
// Define the test - Purpose: Oversized, repeated-key and non-JSON inputs are refused
fn test_hostile_bytes_are_refused() {
    // Loop block: each hostile file - Purpose: All are schema errors
    for bytes in [vec![b' '; 1_048_577], b"{\"a\":1,\"a\":2}".to_vec(), b"not json".to_vec(), "[".repeat(100_000).into_bytes(), vec![0xff, 0xfe]] {
        // Create the store - Purpose: Hold the hostile facts
        let storage = memory(&default_rules(), &json!({}));
        // Replace the facts - Purpose: Raw bytes
        storage.files.borrow_mut().insert("facts.json".into(), bytes);
        // Check - Purpose: Exit two
        assert_eq!(run(&storage, &["evaluate", "--facts", "facts.json", "--rules", "rules.json"]).code, 2);
    }
}

// Mark as a test - Purpose: Run under the test harness
#[test]
// Define the test - Purpose: The local adapter never reads more than one byte past the limit
fn test_local_reading_is_bounded_and_failures_are_exit_three() {
    // Read an endless device - Purpose: Must stop
    assert_eq!(LocalStorage.storage_adapter_read_bytes("/dev/zero", 10).unwrap().len(), 11);
    // Check a folder, a missing file and unsupported or broken addresses - Purpose: All unreadable
    for location in [".", "no/such/file", "ftp://host/file", "gs://", "s3://bucket/a/../b", "abfss://@x/y", ""] {
        // Check - Purpose: Refused
        assert!(LocalStorage.storage_adapter_read_bytes(location, 10).is_err(), "{location}");
    }
}

// Mark as a test - Purpose: Run under the test harness
#[test]
// Define the test - Purpose: Bad arguments are configuration errors and help is success
fn test_argument_errors_are_exit_two() {
    // Create the store - Purpose: Valid inputs
    let storage = memory(&default_rules(), &healthy_with(&[]));
    // Loop block: each bad command line - Purpose: Exit two
    for arguments in [vec![], vec!["dance"], vec!["evaluate"], vec!["evaluate", "--facts", "facts.json", "--rules", "rules.json", "--format", "xml"], vec!["evaluate", "--facts", "facts.json", "--rules", "rules.json", "--as_of", "soon"], vec!["explain", "--facts", "facts.json", "--rules", "rules.json", "--rule_id", "no_such_rule"]] {
        // Check - Purpose: Exit two
        assert_eq!(run(&storage, &arguments).code, 2, "{arguments:?}");
    }
    // Check help and version - Purpose: Exit zero
    assert_eq!((run(&storage, &["--help"]).code, run(&storage, &["--version"]).code), (0, 0));
}

// Mark as a test - Purpose: Run under the test harness
#[test]
// Define the test - Purpose: The text form names the same verdict, rules and causes as the JSON form
fn test_text_matches_json() {
    // Build a run with ranked, unknown and stale entries - Purpose: All sections
    let storage = memory(&default_rules(), &healthy_with(&[("input_shift_flag", json!(true)), ("label_relationship_shift_flag", Value::Null)]));
    // Run both forms - Purpose: Same inputs
    let (json_run, text_run) = (run(&storage, &["evaluate", "--facts", "facts.json", "--rules", "rules.json"]), run(&storage, &["evaluate", "--facts", "facts.json", "--rules", "rules.json", "--format", "text"]));
    // Parse the report - Purpose: Source of truth
    let report: Value = serde_json::from_str(&json_run.output).unwrap();
    // Check verdict, codes and each rule - Purpose: Everything named
    assert!(json_run.code == text_run.code && text_run.output.contains("incomplete"));
    // Loop block: each ranked and unknown rule - Purpose: Named in text
    for item in report["ranked"].as_array().unwrap().iter().chain(report["not_evaluable"].as_array().unwrap()) {
        // Check - Purpose: Rule and cause appear
        assert!(text_run.output.contains(item["rule_id"].as_str().unwrap()) && text_run.output.contains(item["cause_class"].as_str().unwrap()));
    }
}

// Mark as a test - Purpose: Run under the test harness
#[test]
// Define the test - Purpose: Input text cannot send control sequences to a terminal
fn test_control_characters_are_escaped_in_text() {
    // Build facts whose strings carry an escape and a direction override - Purpose: Hostile input
    let mut facts = healthy_with(&[("schema_changed", json!(true))]);
    // Plant them - Purpose: In the model name and a source
    facts["model_name"] = json!("m\u{1b}[31m\u{202e}\nverdict: fake");
    // Plant in a source - Purpose: Another printed field
    facts["facts"]["schema_changed"]["source"] = json!("s\u{9b}\r");
    // Run the three text forms - Purpose: Each prints input text
    let storage = memory(&default_rules(), &facts);
    // Loop block: evaluate and explain - Purpose: Both print the hostile text
    for arguments in [vec!["evaluate", "--facts", "facts.json", "--rules", "rules.json", "--format", "text"], vec!["explain", "--facts", "facts.json", "--rules", "rules.json", "--rule_id", "schema_changed_first", "--format", "text"]] {
        // Run - Purpose: Capture
        let output = run(&storage, &arguments).output;
        // Check - Purpose: Only plain line breaks remain, and no forged line
        assert!(!output.chars().any(|letter| letter != '\n' && (letter.is_control() || letter == '\u{202e}')) && !output.lines().any(|line| line.starts_with("verdict: fake")), "{output}");
    }
}

// Mark as a test - Purpose: Run under the test harness
#[test]
// Define the test - Purpose: Controls that JSON allows unescaped must not reach a terminal from JSON output either
fn test_control_characters_are_escaped_in_json() {
    // Build facts whose model name carries characters JSON need not escape - Purpose: Delete, a C1 control and a direction override
    let mut facts = healthy_with(&[("schema_changed", json!(true))]);
    // Plant them - Purpose: In the model name
    facts["model_name"] = json!("m\u{7f}\u{9b}\u{202e}");
    // Run - Purpose: JSON form
    let result = run(&memory(&default_rules(), &facts), &["evaluate", "--facts", "facts.json", "--rules", "rules.json"]);
    // Check - Purpose: Escaped in the bytes, unchanged in meaning
    assert!(!result.output.trim_end().chars().any(|letter| letter.is_control() || letter == '\u{202e}'), "{}", result.output);
    // Check the meaning - Purpose: A reader decodes the same name
    assert_eq!(serde_json::from_str::<Value>(&result.output).unwrap()["model_name"], facts["model_name"]);
}

// Mark as a test - Purpose: Run under the test harness
#[test]
// Define the test - Purpose: A whole number written with a decimal point is accepted by the schema, so the program accepts it too
fn test_whole_numbers_written_as_decimals_agree_with_the_schema() {
    // Loop block: each numeric setting - Purpose: Standing and age limit
    for pointer in ["/rules/0/standing", "/maximum_fact_age_days"] {
        // Write the number with a point - Purpose: Same value
        let rules = broken(pointer, json!(2.0));
        // Check - Purpose: Both accept
        assert!(schema("rules").is_valid(&rules) && validate(&rules).0 == 0, "{pointer}");
    }
}
