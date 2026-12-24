// Import fact name collection - Purpose: Say which facts a rule used
use crate::condition_evaluation::condition_evaluation_fact_names;
// Import the facts - Purpose: Printed with their times and sources
use crate::facts_reading::Selection;
// Import the rules - Purpose: Printed with their steps
use crate::rules_reading::{Problem, Rule};
// Import the decision - Purpose: The answer being written
use crate::verdict_decision::Decision;
// Import JSON values - Purpose: Documents
use serde_json::{Value, json};
// Import ordered sets - Purpose: Facts used, once each, by name
use std::collections::BTreeSet;

// Define the constant called TOOL_VERSION - Purpose: Recorded in every document
pub const TOOL_VERSION: &str = env!("CARGO_PKG_VERSION");

// Define the run facts shared by report and explanation - Purpose: Model, time and hashes
pub struct RunStamp { pub model_name: String, pub as_of: String, pub rules_hash: String, pub facts_hash: String }

// Define a function called report_writing_used_names with a rule and the selection - Purpose: The usable facts a rule names
fn report_writing_used_names(rule: &Rule, selection: &Selection) -> Vec<String> {
    // Collect every named fact - Purpose: In written order
    let mut names = Vec::new();
    // Collect - Purpose: Walk the condition
    condition_evaluation_fact_names(&rule.condition, &mut names);
    // Keep the usable ones - Purpose: Only these informed the answer
    names.retain(|name| selection.usable.contains_key(name));
    // Return them - Purpose: Done
    names
}

// Define a function called report_writing_report with the decision, the selection and the run stamp - Purpose: Build the published report
pub fn report_writing_report(decision: &Decision, selection: &Selection, stamp: &RunStamp) -> Value {
    // Build the ranked entries - Purpose: In rank order
    let ranked: Vec<Value> = decision.fired.iter().map(|rule| json!({"rule_id": rule.rule_id, "cause_class": rule.cause_class, "standing": rule.standing, "runbook_step": rule.runbook_step, "facts": report_writing_used_names(rule, selection)})).collect();
    // Build the unknown entries - Purpose: In file order
    let not_evaluable: Vec<Value> = decision.not_evaluable.iter().map(|entry| json!({"rule_id": entry.rule.rule_id, "cause_class": entry.rule.cause_class, "standing": entry.rule.standing, "blocking": entry.blocking, "missing_facts": entry.missing_facts})).collect();
    // Gather every usable fact that any rule named, including rules that came out false - Purpose: The reader sees everything the answer relied on
    let used: BTreeSet<String> = decision.considered.iter().flat_map(|rule| report_writing_used_names(rule, selection)).collect();
    // Build the used entries - Purpose: With value, time and source
    let facts_used: Vec<Value> = used.iter().map(|name| { let fact = &selection.usable[name]; json!({"name": name, "value": fact.value, "observed_at": fact.observed_text, "source": fact.source}) }).collect();
    // Build the rejected entries - Purpose: With reasons
    let rejected: Vec<Value> = selection.rejected.iter().map(|(name, (reason, observed))| json!({"name": name, "observed_at": observed, "reason": reason})).collect();
    // Return the report - Purpose: All published fields
    json!({"schema_version": "1", "tool_version": TOOL_VERSION, "model_name": stamp.model_name, "verdict": decision.verdict, "as_of": stamp.as_of, "rules_hash": stamp.rules_hash, "facts_hash": stamp.facts_hash, "ranked": ranked, "not_evaluable": not_evaluable, "facts_used": facts_used, "rejected_facts": rejected})
}

// Define a function called report_writing_explanation with a rule, its trace and the run stamp - Purpose: Build the published explanation
pub fn report_writing_explanation(rule: &Rule, trace: Value, stamp: &RunStamp) -> Value {
    // Return the document - Purpose: Rule, run and trace
    json!({"schema_version": "1", "tool_version": TOOL_VERSION, "model_name": stamp.model_name, "as_of": stamp.as_of, "rules_hash": stamp.rules_hash, "facts_hash": stamp.facts_hash, "rule_id": rule.rule_id, "cause_class": rule.cause_class, "standing": rule.standing, "runbook_step": rule.runbook_step, "when_not_evaluable": if rule.blocks { "block" } else { "note" }, "truth_value": trace["truth_value"].clone(), "condition": trace})
}

// Define a function called report_writing_validation with the problems and the rules hash - Purpose: Build the published validation report
pub fn report_writing_validation(problems: &[Problem], rules_hash: &str) -> Value {
    // Build the problem entries - Purpose: Name, place and message
    let entries: Vec<Value> = problems.iter().map(|item| json!({"problem": item.problem, "location": item.location, "message": item.message})).collect();
    // Return the document - Purpose: Validity, hash and problems
    json!({"schema_version": "1", "tool_version": TOOL_VERSION, "valid": problems.is_empty(), "rules_hash": rules_hash, "problems": entries})
}
