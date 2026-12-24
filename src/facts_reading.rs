// Import the shared field checks - Purpose: Both input files are checked the same way
use crate::rules_reading::{Problem, rules_reading_add, rules_reading_object, rules_reading_text};
// Import JSON values - Purpose: The facts file arrives parsed
use serde_json::Value;
// Import ordered maps - Purpose: Facts are handled in name order
use std::collections::BTreeMap;
// Import dates - Purpose: Times carry offsets
use time::{Duration, OffsetDateTime, UtcOffset, format_description::well_known::Rfc3339};

// Define the structure of one fact - Purpose: Value, time and source
#[derive(Debug, Clone)]
// Hold one fact - Purpose: Parsed time beside the text as written
pub struct Fact { pub value: Value, pub observed_at: OffsetDateTime, pub observed_text: String, pub source: String }

// Define the structure of a checked facts file - Purpose: The model and its facts
#[derive(Debug, Clone)]
// Hold the facts file - Purpose: Name and facts
pub struct FactsFile { pub model_name: String, pub facts: BTreeMap<String, Fact> }

// Define the structure of the selection - Purpose: Which facts may be used and which were rejected with a reason
#[derive(Debug, Clone)]
// Hold the two groups - Purpose: Usable and rejected
pub struct Selection { pub usable: BTreeMap<String, Fact>, pub rejected: BTreeMap<String, (&'static str, String)> }

// Define a function called facts_reading_instant with a text - Purpose: Read a time with an offset and express it in universal time, refusing times outside the calendar range
pub fn facts_reading_instant(text: &str) -> Option<OffsetDateTime> { OffsetDateTime::parse(text, &Rfc3339).ok()?.checked_to_offset(UtcOffset::UTC).filter(|instant| (1..=9999).contains(&instant.year())) }

// Define a function called facts_reading_fact with a value, a place and a problem list - Purpose: Check one fact
fn facts_reading_fact(value: &Value, place: &str, problems: &mut Vec<Problem>) -> Option<Fact> {
    // Check the fields - Purpose: All three are required
    let object = rules_reading_object(value, place, &["value", "observed_at", "source"], &[], problems)?;
    // Read the texts - Purpose: Time and source
    let (observed_text, source) = (rules_reading_text(object, "observed_at", place, problems), rules_reading_text(object, "source", place, problems));
    // Read the value - Purpose: Missing was already reported
    let fact_value = object.get("value")?.clone();
    // Conditional block: only plain values - Purpose: Lists, objects and null say nothing
    if !(fact_value.is_boolean() || fact_value.is_number() || fact_value.is_string()) { rules_reading_add(problems, "value_type", place, "the value must be true, false, a number or a text"); }
    // Read the time - Purpose: An offset is required
    let observed_at = facts_reading_instant(&observed_text);
    // Conditional block: an unreadable time - Purpose: Name it
    if observed_at.is_none() && !observed_text.is_empty() { rules_reading_add(problems, "invalid_time", place, "observed_at must be a date and time with an offset, such as 2026-12-24T00:00:00Z"); }
    // Return the fact - Purpose: Done
    Some(Fact { value: fact_value, observed_at: observed_at?, observed_text, source })
}

// Define a function called facts_reading_parse with a document - Purpose: Return the facts, or every problem found
pub fn facts_reading_parse(document: &Value) -> Result<FactsFile, Vec<Problem>> {
    // Create the problem list - Purpose: Collect all
    let mut problems = Vec::new();
    // Check the top fields - Purpose: All are required
    let Some(object) = rules_reading_object(document, "", &["schema_version", "model_name", "facts"], &[], &mut problems) else { return Err(problems) };
    // Conditional block: only one format version exists - Purpose: Refuse the unknown
    if object.get("schema_version").is_some_and(|found| found != "1") { rules_reading_add(&mut problems, "unsupported_schema_version", "/schema_version", "only version 1 is supported"); }
    // Read the model name - Purpose: Required text
    let model_name = rules_reading_text(object, "model_name", "", &mut problems);
    // Create the map - Purpose: Collect facts
    let mut facts = BTreeMap::new();
    // Conditional block: facts is an object - Purpose: Keys are fact names
    match object.get("facts").map(Value::as_object) {
        // Arm for an object - Purpose: Check each fact
        Some(Some(entries)) => for (name, value) in entries { if let Some(fact) = facts_reading_fact(value, &format!("/facts/{name}"), &mut problems) { facts.insert(name.clone(), fact); } },
        // Arm for another type - Purpose: Name it
        Some(None) => rules_reading_add(&mut problems, "wrong_type", "/facts", "an object is required"),
        // Arm for a missing field - Purpose: Already named
        None => {}
    }
    // Return the file or the problems - Purpose: Any problem refuses the whole file
    if problems.is_empty() { Ok(FactsFile { model_name, facts }) } else { Err(problems) }
}

// Define a function called facts_reading_select with the facts, the evaluation time and the age limit - Purpose: Reject stale and future facts so they count as missing
pub fn facts_reading_select(file: &FactsFile, evaluation_time: OffsetDateTime, maximum_age_days: u64) -> Selection {
    // Convert the limit to a duration - Purpose: Days of twenty-four hours
    let limit = Duration::seconds((maximum_age_days * 86_400) as i64);
    // Create the two maps - Purpose: Sort facts into them
    let mut selection = Selection { usable: BTreeMap::new(), rejected: BTreeMap::new() };
    // Loop block: each fact in name order - Purpose: Judge its age
    for (name, fact) in &file.facts {
        // Measure the age - Purpose: Negative means the future
        let age = evaluation_time - fact.observed_at;
        // Conditional block: sort by age - Purpose: Exactly at the limit is accepted
        if age.is_negative() { selection.rejected.insert(name.clone(), ("from_the_future", fact.observed_text.clone())); } else if age > limit { selection.rejected.insert(name.clone(), ("stale", fact.observed_text.clone())); } else { selection.usable.insert(name.clone(), fact.clone()); }
    }
    // Return the selection - Purpose: Done
    selection
}
