// Declare the shared helpers - Purpose: Reuse the stand-ins and builders
mod common;
// Import the helpers - Purpose: Build documents and run commands
use common::*;
// Import the parser - Purpose: It must never panic
use degradation_triage_tree::strict_json::strict_json_parse;
// Import the property tools - Purpose: Generate many inputs
use proptest::prelude::*;
// Import JSON values - Purpose: Build inputs
use serde_json::{Value, json};

// Define a function called state - Purpose: A flag that is true, false or left out
fn state() -> impl Strategy<Value = Value> { prop_oneof![Just(json!(true)), Just(json!(false)), Just(Value::Null)] }

// Define a function called any_facts - Purpose: Random combinations of every standard fact
fn any_facts() -> impl Strategy<Value = Value> {
    // Combine the fields - Purpose: Flags, an age and two shares
    (state(), state(), state(), state(), state(), 0..400u32, 0..=10u32, 0..=10u32).prop_map(|(code, schema, shift, label, golden, age, before, after)| healthy_with(&[("code_changed", code), ("schema_changed", schema), ("input_shift_flag", shift), ("label_relationship_shift_flag", label), ("golden_set_ok", golden), ("retrain_age_days", json!(age)), ("model_influenced_share_previous", json!(f64::from(before) / 10.0)), ("model_influenced_share_current", json!(f64::from(after) / 10.0))]))
}

// Start the generated tests - Purpose: Each runs on many random inputs
proptest! {
    // Mark as a test - Purpose: Run under the test harness
    #[test]
    // Define the test - Purpose: The verdict always follows the written order of checks, and exit codes follow the verdict
    fn test_verdict_is_consistent(facts in any_facts()) {
        // Evaluate - Purpose: Default rules
        let (code, report) = evaluate(&default_rules(), &facts);
        // Read the ranked list - Purpose: Recompute the verdict independently
        let ranked = report["ranked"].as_array().unwrap();
        // Find the best standing - Purpose: The list is sorted
        let best = ranked.first().map(|item| item["standing"].as_u64().unwrap());
        // Collect the leading causes - Purpose: Distinct names at the best standing
        let leading: std::collections::BTreeSet<&str> = ranked.iter().filter(|item| item["standing"].as_u64() == best).map(|item| item["cause_class"].as_str().unwrap()).collect();
        // Check for a blocking entry - Purpose: As reported
        let blocked = report["not_evaluable"].as_array().unwrap().iter().any(|item| item["blocking"] == true);
        // Derive the verdict - Purpose: The written order
        let expected = if leading.len() > 1 { "ambiguous" } else if blocked { "incomplete" } else if ranked.is_empty() { "no_cause_found" } else { "single_cause" };
        // Check - Purpose: Same verdict and exit code, and sorted standings
        prop_assert_eq!((report["verdict"].as_str().unwrap(), code), (expected, i32::from(expected != "single_cause")));
        // Check the order - Purpose: Standings never decrease
        prop_assert!(ranked.windows(2).all(|pair| pair[0]["standing"].as_u64() <= pair[1]["standing"].as_u64()));
    }

    // Mark as a test - Purpose: Run under the test harness
    #[test]
    // Define the test - Purpose: Same inputs give the same bytes
    fn test_reports_are_reproducible(facts in any_facts()) {
        // Create the store - Purpose: Same inputs twice
        let storage = memory(&default_rules(), &facts);
        // Define the arguments - Purpose: Usual command
        let arguments = ["evaluate", "--facts", "facts.json", "--rules", "rules.json"];
        // Check - Purpose: Byte identical
        prop_assert_eq!(run(&storage, &arguments).output, run(&storage, &arguments).output);
    }

    // Mark as a test - Purpose: Run under the test harness
    #[test]
    // Define the test - Purpose: Removing a fact never turns a not evaluable answer into a different firing rule
    fn test_removing_a_fact_never_adds_a_fired_rule(facts in any_facts(), index in 0..8usize) {
        // Evaluate the full file - Purpose: Baseline
        let (_, full) = evaluate(&default_rules(), &facts);
        // Remove one fact - Purpose: Less knowledge
        let mut less = facts.clone();
        // Pick the name - Purpose: One of the eight standard facts
        let name = healthy()[index].0;
        // Delete it - Purpose: Now unknown
        less["facts"].as_object_mut().unwrap().remove(name);
        // Evaluate again - Purpose: Compare
        let (_, partial) = evaluate(&default_rules(), &less);
        // Collect the fired rule names - Purpose: Both runs
        let names = |report: &Value| report["ranked"].as_array().unwrap().iter().map(|item| item["rule_id"].as_str().unwrap().to_string()).collect::<std::collections::BTreeSet<_>>();
        // Check - Purpose: Unknown never becomes true
        prop_assert!(names(&partial).is_subset(&names(&full)));
    }

    // Mark as a test - Purpose: Run under the test harness
    #[test]
    // Define the test - Purpose: No bytes can make the parser panic
    fn test_parser_never_panics(bytes in proptest::collection::vec(any::<u8>(), 0..300)) {
        // Parse - Purpose: Either answer is fine
        let _ = strict_json_parse(&bytes);
    }
}
