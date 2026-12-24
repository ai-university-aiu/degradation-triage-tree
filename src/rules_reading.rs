// Import JSON values - Purpose: The rules file arrives parsed
use serde_json::{Map, Value};
// Import ordered sets - Purpose: Find repeated names
use std::collections::BTreeSet;

// Define the constant called DEPTH_LIMIT - Purpose: Conditions nested deeper than this are refused
const DEPTH_LIMIT: usize = 32;

// Derive the usual traits - Purpose: Tests print problems
#[derive(Debug, Clone)]
// Define the structure of one problem - Purpose: Name, place and plain explanation
pub struct Problem { pub problem: &'static str, pub location: String, pub message: String }

// Derive the usual traits - Purpose: Operators are copied and compared
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
// Define the comparison operators - Purpose: The six plain ones
pub enum Operator { Equals, NotEquals, AtLeast, AtMost, GreaterThan, LessThan }

// Define the condition forms - Purpose: The whole condition language
#[derive(Debug, Clone)]
// Name the condition type - Purpose: One variant for each form
pub enum Condition {
    // Variant for one comparison - Purpose: Fact against a fixed value
    Compare { fact: String, operator: Operator, value: Value },
    // Variant for a rise - Purpose: One fact minus an earlier one
    Rise { fact: String, earlier_fact: String, value: f64 },
    // Variant for all of - Purpose: Every part
    All(Vec<Condition>),
    // Variant for any of - Purpose: Some part
    Any(Vec<Condition>),
    // Variant for not - Purpose: The opposite
    Not(Box<Condition>),
}

// Define the structure of one rule - Purpose: Condition, cause, standing and next step
#[derive(Debug, Clone)]
// Hold one rule - Purpose: Everything printed or evaluated
pub struct Rule { pub rule_id: String, pub cause_class: String, pub standing: u64, pub condition: Condition, pub runbook_step: String, pub blocks: bool }

// Define the structure of a checked rules file - Purpose: What the decision needs
#[derive(Debug, Clone)]
// Hold the rules file - Purpose: Version, age limit and rules
pub struct RulesFile { pub rules_version: String, pub maximum_fact_age_days: u64, pub rules: Vec<Rule> }

// Define a function called rules_reading_add with a problem list, a name, a place and a message - Purpose: One way to record a problem
pub fn rules_reading_add(problems: &mut Vec<Problem>, problem: &'static str, location: &str, message: &str) {
    // Record it - Purpose: Keep every problem
    problems.push(Problem { problem, location: location.to_string(), message: message.to_string() });
}

// Define a function called rules_reading_object with a value, a place, the required and optional field names - Purpose: Check that a value is an object with exactly the allowed fields
pub fn rules_reading_object<'a>(value: &'a Value, place: &str, required: &[&str], optional: &[&str], problems: &mut Vec<Problem>) -> Option<&'a Map<String, Value>> {
    // Conditional block: not an object - Purpose: Nothing more can be checked
    let Some(object) = value.as_object() else { rules_reading_add(problems, "wrong_type", place, "an object is required"); return None; };
    // Loop block: every required field must be there - Purpose: Name the missing ones
    for name in required.iter().filter(|name| !object.contains_key(**name)) { rules_reading_add(problems, "missing_field", place, &format!("the field {name} is missing")); }
    // Loop block: no other field may be there - Purpose: A misspelled field must not be ignored
    for name in object.keys().filter(|name| !required.contains(&name.as_str()) && !optional.contains(&name.as_str())) { rules_reading_add(problems, "unknown_field", place, &format!("the field {name} is not known")); }
    // Return the object - Purpose: Continue checking
    Some(object)
}

// Define a function called rules_reading_whole with a value - Purpose: A whole number that is not negative, however it is written, as the published schema allows
fn rules_reading_whole(value: &Value) -> Option<u64> { value.as_u64().or_else(|| value.as_f64().filter(|number| number.fract() == 0.0 && *number >= 0.0 && *number <= 9_007_199_254_740_992.0).map(|number| number as u64)) }

// Define a function called rules_reading_text with an object, a field and a place - Purpose: Fetch a text field that may not be empty
pub fn rules_reading_text(object: &Map<String, Value>, field: &str, place: &str, problems: &mut Vec<Problem>) -> String {
    // Conditional block: choose by what is there - Purpose: A missing field was already reported
    match object.get(field).map(|value| value.as_str()) {
        // Arm for good text - Purpose: Return it
        Some(Some(text)) if !text.is_empty() => text.to_string(),
        // Arm for a missing field - Purpose: Already named
        None => String::new(),
        // Arm for anything else - Purpose: Name the field
        Some(_) => { rules_reading_add(problems, "wrong_type", &format!("{place}/{field}"), "a text that is not empty is required"); String::new() }
    }
}

// Define a function called rules_reading_list with a value and a place - Purpose: Fetch a list that may not be empty
fn rules_reading_list<'a>(value: Option<&'a Value>, place: &str, problems: &mut Vec<Problem>) -> &'a [Value] {
    // Conditional block: choose by what is there - Purpose: A missing field was already reported
    match value.map(|found| found.as_array()) {
        // Arm for a filled list - Purpose: Return it
        Some(Some(items)) if !items.is_empty() => items,
        // Arm for an empty list - Purpose: Nothing to check is a mistake
        Some(Some(_)) => { rules_reading_add(problems, "empty_list", place, "the list is empty"); &[] }
        // Arm for another type - Purpose: Name the place
        Some(None) => { rules_reading_add(problems, "wrong_type", place, "a list is required"); &[] }
        // Arm for a missing field - Purpose: Already named
        None => &[],
    }
}

// Define a function called rules_reading_comparison with an object, a place and a problem list - Purpose: Check one comparison or rise comparison
fn rules_reading_comparison(value: &Value, place: &str, problems: &mut Vec<Problem>) -> Option<Condition> {
    // Read the operator name first - Purpose: It decides which fields are allowed
    let operator = value.get("operator").and_then(Value::as_str);
    // Set the required fields - Purpose: A rise needs the earlier fact
    let required: &[&str] = if operator == Some("increased_by_at_least") { &["fact", "operator", "earlier_fact", "value"] } else { &["fact", "operator", "value"] };
    // Check the object - Purpose: Fields
    let object = rules_reading_object(value, place, required, &[], problems)?;
    // Read the fact name - Purpose: Required text
    let fact = rules_reading_text(object, "fact", place, problems);
    // Read the compared value - Purpose: Missing was already reported
    let compared = object.get("value")?.clone();
    // Choose by operator - Purpose: Each has its own value types
    let chosen = match operator {
        // Arm for a rise - Purpose: Needs a number and an earlier fact
        Some("increased_by_at_least") => {
            // Read the earlier fact - Purpose: Required text
            let earlier_fact = rules_reading_text(object, "earlier_fact", place, problems);
            // Conditional block: the threshold must be a number - Purpose: Text cannot be subtracted
            let Some(number) = compared.as_f64() else { rules_reading_add(problems, "value_type", place, "a number is required"); return None; };
            // Return the rise - Purpose: Done
            return Some(Condition::Rise { fact, earlier_fact, value: number });
        }
        // Arms for the six comparisons - Purpose: Map the names
        Some("equals") => Operator::Equals, Some("not_equals") => Operator::NotEquals, Some("at_least") => Operator::AtLeast, Some("at_most") => Operator::AtMost, Some("greater_than") => Operator::GreaterThan, Some("less_than") => Operator::LessThan,
        // Arm for anything else - Purpose: Name it
        _ => { rules_reading_add(problems, "unknown_operator", place, "the operator is not known"); return None; }
    };
    // Decide which value types fit - Purpose: Order needs numbers, equality takes any plain value
    let fits = if matches!(chosen, Operator::Equals | Operator::NotEquals) { compared.is_boolean() || compared.is_number() || compared.is_string() } else { compared.is_number() };
    // Conditional block: wrong value type - Purpose: Name it
    if !fits { rules_reading_add(problems, "value_type", place, "the value has a type this operator cannot compare"); }
    // Return the comparison - Purpose: Done
    Some(Condition::Compare { fact, operator: chosen, value: compared })
}

// Define a function called rules_reading_condition with a value, a depth, a place and a problem list - Purpose: Check one condition and everything inside it
fn rules_reading_condition(value: &Value, depth: usize, place: &str, problems: &mut Vec<Problem>) -> Option<Condition> {
    // Conditional block: too deep - Purpose: Bound the recursion
    if depth > DEPTH_LIMIT { rules_reading_add(problems, "nesting_too_deep", place, "conditions are nested too deeply"); return None; }
    // Find which grouping word is used - Purpose: A comparison uses none
    let group = ["all_of", "any_of", "not"].into_iter().find(|word| value.get(word).is_some());
    // Conditional block: no grouping word means a comparison - Purpose: Leaf case
    let Some(word) = group else { return rules_reading_comparison(value, place, problems) };
    // Check there is no other field - Purpose: One form at a time
    rules_reading_object(value, place, &[word], &[], problems)?;
    // Build the inner place - Purpose: Point at the part
    let inner_place = format!("{place}/{word}");
    // Conditional block: not holds one condition - Purpose: Recurse once
    if word == "not" { return rules_reading_condition(&value[word], depth + 1, &inner_place, problems).map(|inner| Condition::Not(Box::new(inner))); }
    // Check the parts - Purpose: Every one, so every problem is named
    let parts: Vec<Condition> = rules_reading_list(value.get(word), &inner_place, problems).iter().enumerate().filter_map(|(index, part)| rules_reading_condition(part, depth + 1, &format!("{inner_place}/{index}"), problems)).collect();
    // Return the group - Purpose: By word
    Some(if word == "all_of" { Condition::All(parts) } else { Condition::Any(parts) })
}

// Define a function called rules_reading_rule with a value, a place, the allowed causes and a problem list - Purpose: Check one rule
fn rules_reading_rule(value: &Value, place: &str, causes: &BTreeSet<String>, problems: &mut Vec<Problem>) -> Option<Rule> {
    // Check the fields - Purpose: Only one is optional
    let object = rules_reading_object(value, place, &["rule_id", "cause_class", "standing", "condition", "runbook_step"], &["when_not_evaluable"], problems)?;
    // Read the three texts - Purpose: Name, cause and step
    let (rule_id, cause_class, runbook_step) = (rules_reading_text(object, "rule_id", place, problems), rules_reading_text(object, "cause_class", place, problems), rules_reading_text(object, "runbook_step", place, problems));
    // Conditional block: the cause must be listed - Purpose: Catch misspellings
    if !cause_class.is_empty() && !causes.contains(&cause_class) { rules_reading_add(problems, "unknown_cause_class", place, &format!("the cause class {cause_class} is not listed")); }
    // Read the standing - Purpose: A whole number of at least one
    let standing = object.get("standing").and_then(rules_reading_whole).unwrap_or(0);
    // Conditional block: bad standing - Purpose: Name it
    if standing < 1 && object.contains_key("standing") { rules_reading_add(problems, "invalid_standing", place, "the standing must be a whole number of at least one"); }
    // Read the blocking setting - Purpose: Block is the default
    let blocks = match object.get("when_not_evaluable").map(|found| found.as_str()) { None | Some(Some("block")) => true, Some(Some("note")) => false, _ => { rules_reading_add(problems, "invalid_when_not_evaluable", place, "the setting must be block or note"); true } };
    // Check the condition - Purpose: Missing was already reported
    let condition = rules_reading_condition(object.get("condition")?, 1, &format!("{place}/condition"), problems)?;
    // Return the rule - Purpose: Done
    Some(Rule { rule_id, cause_class, standing, condition, runbook_step, blocks })
}

// Define a function called rules_reading_causes with a value and a problem list - Purpose: Check the list of allowed cause classes
fn rules_reading_causes(value: Option<&Value>, problems: &mut Vec<Problem>) -> BTreeSet<String> {
    // Create the set - Purpose: Collect names
    let mut causes = BTreeSet::new();
    // Loop block: each name - Purpose: Text, listed once
    for (index, item) in rules_reading_list(value, "/cause_classes", problems).iter().enumerate() {
        // Choose by content - Purpose: Name each defect
        match item.as_str() {
            // Arm for a good name - Purpose: Refuse a second listing
            Some(name) if !name.is_empty() => if !causes.insert(name.to_string()) { rules_reading_add(problems, "repeated_cause_class", &format!("/cause_classes/{index}"), &format!("{name} is listed twice")); },
            // Arm for anything else - Purpose: Wrong type
            _ => rules_reading_add(problems, "wrong_type", &format!("/cause_classes/{index}"), "a text that is not empty is required"),
        }
    }
    // Return the set - Purpose: Rules are checked against it
    causes
}

// Define a function called rules_reading_check with a document - Purpose: Return the usable rules, or every problem found
pub fn rules_reading_check(document: &Value) -> Result<RulesFile, Vec<Problem>> {
    // Create the problem list - Purpose: Collect all
    let mut problems = Vec::new();
    // Check the top fields - Purpose: All are required
    let Some(object) = rules_reading_object(document, "", &["schema_version", "rules_version", "maximum_fact_age_days", "cause_classes", "rules"], &[], &mut problems) else { return Err(problems) };
    // Conditional block: only one format version exists - Purpose: Refuse the unknown
    if object.get("schema_version").is_some_and(|found| found != "1") { rules_reading_add(&mut problems, "unsupported_schema_version", "/schema_version", "only version 1 is supported"); }
    // Read the rules version - Purpose: Required text
    let rules_version = rules_reading_text(object, "rules_version", "", &mut problems);
    // Read the age limit - Purpose: A whole number with a sane ceiling
    let age = object.get("maximum_fact_age_days").and_then(rules_reading_whole).filter(|days| *days <= 1_000_000);
    // Conditional block: bad age limit - Purpose: Name it
    if age.is_none() && object.contains_key("maximum_fact_age_days") { rules_reading_add(&mut problems, "invalid_maximum_fact_age", "/maximum_fact_age_days", "a whole number from 0 to 1000000 is required"); }
    // Read the causes - Purpose: Rules are checked against them
    let causes = rules_reading_causes(object.get("cause_classes"), &mut problems);
    // Create the rule list and the seen names - Purpose: Find repeats
    let (mut rules, mut seen) = (Vec::new(), BTreeSet::new());
    // Loop block: each rule - Purpose: In file order
    for (index, value) in rules_reading_list(object.get("rules"), "/rules", &mut problems).iter().enumerate() {
        // Name the place - Purpose: Point at the rule
        let place = format!("/rules/{index}");
        // Conditional block: a repeated name is a problem - Purpose: Explanations pick a rule by name
        if let Some(name) = value.get("rule_id").and_then(Value::as_str) && !seen.insert(name.to_string()) { rules_reading_add(&mut problems, "repeated_rule_identifier", &place, &format!("the rule_id {name} is used twice")); }
        // Check the rule - Purpose: Keep the good ones
        rules.extend(rules_reading_rule(value, &place, &causes, &mut problems));
    }
    // Return the file or the problems - Purpose: Any problem refuses the whole file
    if problems.is_empty() { Ok(RulesFile { rules_version, maximum_fact_age_days: age.unwrap_or(0), rules }) } else { Err(problems) }
}
