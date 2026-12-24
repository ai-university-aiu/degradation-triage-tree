// Import the canonical form - Purpose: JSON output starts from it
use crate::canonical_hashing::canonical_hashing_text;
// Import JSON values - Purpose: The text form is printed from the JSON document, so the two cannot disagree
use serde_json::Value;

// Define a function called report_text_unsafe with a character - Purpose: Controls, line separators, invisible marks and direction overrides can disturb a terminal
fn report_text_unsafe(letter: char) -> bool { letter.is_control() || matches!(letter, '\u{200b}'..='\u{200f}' | '\u{2028}'..='\u{202e}' | '\u{2060}'..='\u{2069}' | '\u{feff}') }

// Define a function called report_text_clean with a text - Purpose: Show control and direction characters as visible codes so input text cannot disturb a terminal or forge a line
pub fn report_text_clean(text: &str) -> String {
    // Replace each unsafe character - Purpose: Keep everything else
    text.chars().map(|letter| if report_text_unsafe(letter) { format!("\\u{{{:04x}}}", u32::from(letter)) } else { letter.to_string() }).collect()
}

// Define a function called report_text_json with a document - Purpose: Canonical JSON in which unsafe characters are written as JSON escapes, so the meaning is unchanged
pub fn report_text_json(document: &Value) -> String {
    // Escape them - Purpose: In canonical JSON they can only occur inside texts, and all of them fit in four hexadecimal digits
    canonical_hashing_text(document).chars().map(|letter| if report_text_unsafe(letter) { format!("\\u{:04x}", u32::from(letter)) } else { letter.to_string() }).collect()
}

// Define a function called report_text_field with a value - Purpose: One field as safe plain text
fn report_text_field(value: &Value) -> String {
    // Conditional block: texts print without quotes - Purpose: Easier to read
    report_text_clean(&value.as_str().map_or_else(|| value.to_string(), String::from))
}

// Define a function called report_text_items with a value - Purpose: A list field, or nothing
fn report_text_items(value: &Value) -> &[Value] { value.as_array().map_or(&[], Vec::as_slice) }

// Define a function called report_text_names with a value - Purpose: A list of names on one line
fn report_text_names(value: &Value) -> String { report_text_items(value).iter().map(report_text_field).collect::<Vec<_>>().join(", ") }

// Define a function called report_text_report with a report - Purpose: Sentences for the verdict, causes, unknown rules and facts
pub fn report_text_report(report: &Value) -> String {
    // Define the field printer - Purpose: Short name
    let field = report_text_field;
    // Start with the verdict and the run - Purpose: The answer first
    let mut lines = vec![format!("verdict: {}", field(&report["verdict"])), format!("model: {}", field(&report["model_name"])), format!("evaluated as of: {}", field(&report["as_of"])), format!("rules hash: {}", field(&report["rules_hash"])), format!("facts hash: {}", field(&report["facts_hash"]))];
    // Loop block: each ranked cause - Purpose: Cause, rule and step
    for (index, item) in report_text_items(&report["ranked"]).iter().enumerate() {
        // Add the two lines - Purpose: One cause
        lines.extend([format!("cause {}: {} from rule {} at standing {}, facts {}", index + 1, field(&item["cause_class"]), field(&item["rule_id"]), item["standing"], report_text_names(&item["facts"])), format!("next step: {}", field(&item["runbook_step"]))]);
    }
    // Loop block: each unknown rule - Purpose: What is missing
    for item in report_text_items(&report["not_evaluable"]) { lines.push(format!("not evaluable: rule {} for {}, {}, missing {}", field(&item["rule_id"]), field(&item["cause_class"]), if item["blocking"] == true { "blocking" } else { "noted" }, report_text_names(&item["missing_facts"]))); }
    // Loop block: each fact used - Purpose: Value, time and source
    for item in report_text_items(&report["facts_used"]) { lines.push(format!("fact used: {} = {}, observed {}, source {}", field(&item["name"]), field(&item["value"]), field(&item["observed_at"]), field(&item["source"]))); }
    // Loop block: each rejected fact - Purpose: Why it was not used
    for item in report_text_items(&report["rejected_facts"]) { lines.push(format!("fact rejected: {}, observed {}, {}", field(&item["name"]), field(&item["observed_at"]), field(&item["reason"]))); }
    // Join the lines - Purpose: One line each
    lines.join("\n") + "\n"
}

// Define a function called report_text_trace with a node, a depth and the lines - Purpose: One line for each part of a condition and each fact behind it
fn report_text_trace(node: &Value, depth: usize, lines: &mut Vec<String>) {
    // Indent by depth - Purpose: Show which part is inside which
    let indent = "  ".repeat(depth);
    // Add the part - Purpose: Text and truth value
    lines.push(format!("{indent}{}: {}", report_text_field(&node["truth_value"]), report_text_field(&node["text"])));
    // Loop block: each fact of the part - Purpose: Status, value, time and source
    for fact in report_text_items(&node["facts"]) {
        // Collect the details present - Purpose: Missing facts have none
        let details: Vec<String> = ["value", "observed_at", "source"].iter().filter_map(|key| fact.get(key).map(|value| format!("{key} {}", report_text_field(value)))).collect();
        // Add the line - Purpose: One fact
        lines.push(format!("{indent}  fact {}: {} {}", report_text_field(&fact["name"]), report_text_field(&fact["status"]), details.join(", ")).trim_end().to_string());
    }
    // Loop block: each inner part - Purpose: Recurse
    for part in report_text_items(&node["parts"]) { report_text_trace(part, depth + 1, lines); }
}

// Define a function called report_text_explanation with an explanation - Purpose: The explanation as sentences
pub fn report_text_explanation(explanation: &Value) -> String {
    // Start with the rule - Purpose: What is explained
    let mut lines = vec![format!("rule {} is {}", report_text_field(&explanation["rule_id"]), report_text_field(&explanation["truth_value"])), format!("cause class: {}, standing {}, when not evaluable {}", report_text_field(&explanation["cause_class"]), explanation["standing"], report_text_field(&explanation["when_not_evaluable"])), format!("next step: {}", report_text_field(&explanation["runbook_step"]))];
    // Add the trace - Purpose: Every part
    report_text_trace(&explanation["condition"], 0, &mut lines);
    // Join the lines - Purpose: One line each
    lines.join("\n") + "\n"
}

// Define a function called report_text_validation with a validation report - Purpose: Say whether the file is valid and list every problem
pub fn report_text_validation(validation: &Value) -> String {
    // Start with the answer - Purpose: Valid or not
    let mut lines = vec![if validation["valid"] == true { format!("the rules file is valid, rules hash {}", report_text_field(&validation["rules_hash"])) } else { "the rules file is not valid".to_string() }];
    // Loop block: each problem - Purpose: Name, place and message
    for item in report_text_items(&validation["problems"]) { lines.push(format!("problem {} at {}: {}", report_text_field(&item["problem"]), report_text_field(&item["location"]), report_text_field(&item["message"]))); }
    // Join the lines - Purpose: One line each
    lines.join("\n") + "\n"
}
