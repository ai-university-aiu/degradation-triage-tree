// Declare the shared helpers - Purpose: Reuse the stand-ins and builders
mod common;
// Import the helpers - Purpose: Build documents and run commands
use common::*;
// Import the hashing functions - Purpose: Check canonical form and hashes directly
use degradation_triage_tree::canonical_hashing::{canonical_hashing_digest, canonical_hashing_hash};
// Import the strict parser - Purpose: Check repeated keys directly
use degradation_triage_tree::strict_json::strict_json_parse;
// Import JSON values - Purpose: Build inputs
use serde_json::{Value, json};

// Define a function called one_rule with a condition and a block setting - Purpose: A rules file holding a single rule
fn one_rule(condition: Value, when: &str) -> Value {
    // Return the file - Purpose: Smallest valid rules file
    json!({"schema_version": "1", "rules_version": "test", "maximum_fact_age_days": 7, "cause_classes": ["alpha", "beta"], "rules": [{"rule_id": "only", "cause_class": "alpha", "standing": 1, "condition": condition, "runbook_step": "step", "when_not_evaluable": when}]})
}

// Define a function called leaf with a name - Purpose: A comparison that is true, false or unknown by the facts given
fn leaf(name: &str) -> Value { json!({"fact": name, "operator": "equals", "value": true}) }

// Define a function called truth with a condition - Purpose: Learn the truth value through the explain command
fn truth(condition: Value) -> String {
    // Give a true fact and a false fact, and leave missing absent - Purpose: All three values are available
    let storage = memory(&one_rule(condition, "block"), &facts(&[("yes", json!(true)), ("no", json!(false))]));
    // Explain the rule - Purpose: The explanation shows the value
    let result = run(&storage, &["explain", "--facts", "facts.json", "--rules", "rules.json", "--rule_id", "only"]);
    // Return the value - Purpose: One of three words
    serde_json::from_str::<Value>(&result.output).unwrap()["truth_value"].as_str().unwrap().to_string()
}

// Mark as a test - Purpose: Run under the test harness
#[test]
// Define the test - Purpose: A false part decides all_of even beside an unknown part
fn test_all_of_false_wins_over_unknown() {
    // Check the decided and undecided cases - Purpose: Three truth values
    assert_eq!(truth(json!({"all_of": [leaf("missing"), leaf("no")]})), "false");
    // Check unknown beside true - Purpose: Nothing decides it
    assert_eq!(truth(json!({"all_of": [leaf("missing"), leaf("yes")]})), "unknown");
    // Check all true - Purpose: The ordinary case
    assert_eq!(truth(json!({"all_of": [leaf("yes"), leaf("yes")]})), "true");
}

// Mark as a test - Purpose: Run under the test harness
#[test]
// Define the test - Purpose: A true part decides any_of even beside an unknown part
fn test_any_of_true_wins_over_unknown() {
    // Check the decided case - Purpose: True wins
    assert_eq!(truth(json!({"any_of": [leaf("missing"), leaf("yes")]})), "true");
    // Check unknown beside false - Purpose: Nothing decides it
    assert_eq!(truth(json!({"any_of": [leaf("missing"), leaf("no")]})), "unknown");
    // Check all false - Purpose: The ordinary case
    assert_eq!(truth(json!({"any_of": [leaf("no"), leaf("no")]})), "false");
}

// Mark as a test - Purpose: Run under the test harness
#[test]
// Define the test - Purpose: Negation never turns ignorance into an answer
fn test_not_keeps_unknown() {
    // Check the three values - Purpose: Negation table
    assert_eq!((truth(json!({"not": leaf("missing")})), truth(json!({"not": leaf("yes")})), truth(json!({"not": leaf("no")}))), ("unknown".into(), "false".into(), "true".into()));
}

// Mark as a test - Purpose: Run under the test harness
#[test]
// Define the test - Purpose: Every comparison operator, on both sides of its edge
fn test_every_operator_on_both_sides() {
    // Loop block: each operator against the value five - Purpose: Table of expectations for facts four, five, six
    for (operator, expected) in [("equals", [false, true, false]), ("not_equals", [true, false, true]), ("at_least", [false, true, true]), ("at_most", [true, true, false]), ("greater_than", [false, false, true]), ("less_than", [true, false, false])] {
        // Loop block: each fact value - Purpose: Below, at and above
        for (number, want) in [4, 5, 6].into_iter().zip(expected) {
            // Evaluate - Purpose: Fired means single cause, otherwise none
            let (code, report) = evaluate(&one_rule(json!({"fact": "count", "operator": operator, "value": 5}), "block"), &facts(&[("count", json!(number))]));
            // Check - Purpose: Verdict follows the comparison
            assert_eq!((report["verdict"] == "single_cause", code), (want, if want { 0 } else { 1 }), "{operator} {number}");
        }
    }
}

// Mark as a test - Purpose: Run under the test harness
#[test]
// Define the test - Purpose: A missing fact is unknown and the rule is listed as not evaluable
fn test_missing_fact_makes_rule_not_evaluable() {
    // Evaluate with no facts - Purpose: Nothing is known
    let (code, report) = evaluate(&one_rule(leaf("absent"), "block"), &facts(&[]));
    // Check - Purpose: Listed with the missing name
    assert_eq!((code, &report["verdict"], &report["not_evaluable"][0]["missing_facts"]), (1, &json!("incomplete"), &json!(["absent"])));
}

// Mark as a test - Purpose: Run under the test harness
#[test]
// Define the test - Purpose: Rounding in binary arithmetic cannot hide an exact rise of one tenth
fn test_rise_of_exactly_one_tenth_fires() {
    // Loop block: pairs that differ by exactly one tenth in decimal - Purpose: Some are inexact in binary
    for (earlier, later) in [(0.2, 0.3), (0.6, 0.7), (0.0, 0.1), (0.7, 0.8)] {
        // Evaluate - Purpose: Default rules
        let (_, report) = evaluate(&default_rules(), &healthy_with(&[("model_influenced_share_previous", json!(earlier)), ("model_influenced_share_current", json!(later))]));
        // Check - Purpose: The feedback rule fired
        assert_eq!(causes(&report), vec!["suspected_feedback_loop"], "{earlier} {later}");
    }
    // Evaluate a rise one millionth short - Purpose: The edge from below
    let (_, short) = evaluate(&default_rules(), &healthy_with(&[("model_influenced_share_current", json!(0.299999))]));
    // Check - Purpose: It did not fire
    assert!(causes(&short).is_empty());
}

// Define a function called aged with an observation time - Purpose: Evaluate one fact observed at that time
fn aged(observed_at: &str) -> Value {
    // Build the facts - Purpose: One true fact
    let document = json!({"schema_version": "1", "model_name": "m", "facts": {"yes": {"value": true, "observed_at": observed_at, "source": "s"}}});
    // Return the report - Purpose: Inspect rejections
    evaluate(&one_rule(leaf("yes"), "block"), &document).1
}

// Mark as a test - Purpose: Run under the test harness
#[test]
// Define the test - Purpose: Exactly seven days old is still usable
fn test_fact_at_age_limit_is_accepted() {
    // Check at the limit, also written with another offset - Purpose: Offsets are honoured
    assert_eq!((aged("2026-12-17T00:00:00Z")["verdict"].clone(), aged("2026-12-17T02:00:00+02:00")["verdict"].clone()), (json!("single_cause"), json!("single_cause")));
}

// Mark as a test - Purpose: Run under the test harness
#[test]
// Define the test - Purpose: One second past the limit is stale
fn test_fact_past_age_limit_is_rejected() {
    // Evaluate - Purpose: One second too old
    let report = aged("2026-12-16T23:59:59Z");
    // Check - Purpose: Rejected and treated as missing
    assert_eq!((&report["rejected_facts"][0]["reason"], &report["verdict"]), (&json!("stale"), &json!("incomplete")));
}

// Mark as a test - Purpose: Run under the test harness
#[test]
// Define the test - Purpose: A fact from the future is rejected
fn test_future_fact_is_rejected() {
    // Check - Purpose: One second after the evaluation time
    assert_eq!(aged("2026-12-24T00:00:01Z")["rejected_facts"][0]["reason"], "from_the_future");
}

// Mark as a test - Purpose: Run under the test harness
#[test]
// Define the test - Purpose: Two causes at the best standing are never settled by guessing
fn test_two_leading_causes_are_ambiguous() {
    // Evaluate - Purpose: Concept drift and feedback loop share standing three
    let (code, report) = evaluate(&default_rules(), &healthy_with(&[("label_relationship_shift_flag", json!(true)), ("model_influenced_share_current", json!(0.4))]));
    // Check - Purpose: Both listed
    assert_eq!((code, &report["verdict"], causes(&report)), (1, &json!("ambiguous"), vec!["concept_drift".to_string(), "suspected_feedback_loop".to_string()]));
}

// Mark as a test - Purpose: Run under the test harness
#[test]
// Define the test - Purpose: Two rules naming one cause agree and do not tie
fn test_two_rules_with_one_cause_are_single_cause() {
    // Evaluate - Purpose: Schema change and failing golden set both say skew
    let (code, report) = evaluate(&default_rules(), &healthy_with(&[("schema_changed", json!(true)), ("code_changed", json!(true)), ("golden_set_ok", json!(false))]));
    // Check - Purpose: One cause, ranked in file order, then the weaker rule
    assert_eq!((code, &report["verdict"], report["ranked"].as_array().unwrap().len()), (0, &json!("single_cause"), 3));
}

// Mark as a test - Purpose: Run under the test harness
#[test]
// Define the test - Purpose: An unknown rule that could overturn the answer blocks it
fn test_blocking_unknown_rule_gives_incomplete() {
    // Evaluate - Purpose: Inputs shifted while labels are unknown
    let (code, report) = evaluate(&default_rules(), &healthy_with(&[("input_shift_flag", json!(true)), ("label_relationship_shift_flag", Value::Null)]));
    // Check - Purpose: Incomplete and marked blocking
    assert_eq!((code, &report["verdict"], &report["not_evaluable"][0]["blocking"]), (1, &json!("incomplete"), &json!(true)));
}

// Mark as a test - Purpose: Run under the test harness
#[test]
// Define the test - Purpose: A rule marked note is reported without blocking
fn test_noted_unknown_rule_does_not_block() {
    // Evaluate - Purpose: Retrain age is left out
    let (code, report) = evaluate(&default_rules(), &healthy_with(&[("input_shift_flag", json!(true)), ("retrain_age_days", Value::Null)]));
    // Check - Purpose: Still a single cause
    assert_eq!((code, &report["verdict"], &report["not_evaluable"][0]["blocking"]), (0, &json!("single_cause"), &json!(false)));
}

// Mark as a test - Purpose: Run under the test harness
#[test]
// Define the test - Purpose: A weaker unknown rule cannot overturn a stronger answer
fn test_weaker_unknown_rule_does_not_block() {
    // Evaluate - Purpose: Schema changed at standing one while labels are unknown
    let (code, _) = evaluate(&default_rules(), &healthy_with(&[("schema_changed", json!(true)), ("label_relationship_shift_flag", Value::Null)]));
    // Check - Purpose: The answer stands
    assert_eq!(code, 0);
}

// Mark as a test - Purpose: Run under the test harness
#[test]
// Define the test - Purpose: Calm facts name no cause
fn test_nothing_fired_and_nothing_blocking_gives_no_cause_found() {
    // Evaluate - Purpose: All healthy
    let (code, report) = evaluate(&default_rules(), &healthy_with(&[]));
    // Check - Purpose: A finding with exit code one
    assert_eq!((code, &report["verdict"]), (1, &json!("no_cause_found")));
}

// Mark as a test - Purpose: Run under the test harness
#[test]
// Define the test - Purpose: The hash depends on content, not on layout
fn test_hash_ignores_key_order_and_spacing() {
    // Parse two layouts - Purpose: Same content
    let (first, second) = (strict_json_parse(br#"{"b":1,"a":[2,{"d":3,"c":4}]}"#).unwrap(), strict_json_parse(b"{ \"a\" : [2, {\"c\":4, \"d\":3}],\n \"b\" : 1 }").unwrap());
    // Check equal and changed - Purpose: A changed value changes the hash
    assert_eq!((canonical_hashing_hash(&first) == canonical_hashing_hash(&second), canonical_hashing_hash(&first) == canonical_hashing_hash(&json!({"a": [2, {"c": 4, "d": 3}], "b": 2}))), (true, false));
}

// Mark as a test - Purpose: Run under the test harness
#[test]
// Define the test - Purpose: The hash is real SHA-256
fn test_hash_matches_published_example() {
    // Check the published value for the three letters abc - Purpose: From the standard's examples
    assert_eq!(canonical_hashing_digest(b"abc"), "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad");
}

// Mark as a test - Purpose: Run under the test harness
#[test]
// Define the test - Purpose: A repeated key would silently drop a value
fn test_repeated_key_is_refused() {
    // Check top level and nested, also written with an escape - Purpose: All are the same key
    for text in [r#"{"a":1,"a":2}"#, r#"{"x":[{"a":1,"a":1}]}"#, r#"{"a":1,"\u0061":2}"#] {
        // Check refused and named - Purpose: The message names the key
        assert!(strict_json_parse(text.as_bytes()).unwrap_err().contains("repeated key \"a\""), "{text}");
    }
    // Check trailing text is refused - Purpose: One document only
    assert!(strict_json_parse(b"{} {}").is_err());
}

// Mark as a test - Purpose: Run under the test harness
#[test]
// Define the test - Purpose: A fact of the wrong type is an error, not a false answer
fn test_wrong_fact_type_is_a_schema_error() {
    // Evaluate - Purpose: Text where a flag is compared
    let result = run(&memory(&default_rules(), &healthy_with(&[("schema_changed", json!("yes"))])), &["evaluate", "--facts", "facts.json", "--rules", "rules.json"]);
    // Check - Purpose: Exit two, naming the fact, and no report
    assert_eq!((result.code, result.error.contains("schema_changed"), result.output.as_str()), (2, true, ""));
}

// Mark as a test - Purpose: Run under the test harness
#[test]
// Define the test - Purpose: Whole numbers too large for a decimal type still compare exactly
fn test_large_whole_numbers_compare_exactly() {
    // Evaluate - Purpose: Two numbers that round to the same decimal
    let (_, report) = evaluate(&one_rule(json!({"fact": "big", "operator": "equals", "value": 9007199254740993u64}), "block"), &facts(&[("big", json!(9007199254740992u64))]));
    // Check - Purpose: They are different
    assert_eq!(report["verdict"], "no_cause_found");
}

// Mark as a test - Purpose: Run under the test harness
#[test]
// Define the test - Purpose: An unknown rule as strong as the best fired rule could create a tie, so it blocks
fn test_unknown_rule_at_the_best_standing_blocks() {
    // Evaluate - Purpose: Concept drift fires at standing three while the feedback share is missing and set to block
    let mut rules = default_rules();
    // Make the feedback rule blocking - Purpose: It shares standing three
    rules["rules"][4]["when_not_evaluable"] = json!("block");
    // Run - Purpose: One share left out
    let (code, report) = evaluate(&rules, &healthy_with(&[("label_relationship_shift_flag", json!(true)), ("model_influenced_share_current", Value::Null)]));
    // Check - Purpose: Incomplete
    assert_eq!((code, &report["verdict"]), (1, &json!("incomplete")));
}

// Mark as a test - Purpose: Run under the test harness
#[test]
// Define the test - Purpose: Half a millionth rounds away from zero, on both sides
fn test_halves_of_a_millionth_round_away_from_zero() {
    // Loop block: a rise and a fall of half a millionth - Purpose: Both directions
    for (later, threshold) in [(0.0000005, 0.000001), (-0.0000005, -0.000001)] {
        // Build a rise rule - Purpose: Threshold of one millionth
        let rules = one_rule(json!({"fact": "later", "operator": "increased_by_at_least", "earlier_fact": "earlier", "value": threshold}), "block");
        // Evaluate - Purpose: Fires only with the written rounding
        let (code, _) = evaluate(&rules, &facts(&[("later", json!(later)), ("earlier", json!(0))]));
        // Check - Purpose: Fired
        assert_eq!(code, 0, "{later}");
    }
}
