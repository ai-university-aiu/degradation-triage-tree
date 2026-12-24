// Import the error helper - Purpose: A fact of the wrong type is a schema error
use crate::error_model::{Outcome, error_model_configuration};
// Import the facts - Purpose: Conditions read usable facts
use crate::facts_reading::{Fact, Selection};
// Import the condition forms - Purpose: What is evaluated
use crate::rules_reading::{Condition, Operator};
// Import JSON values - Purpose: Compare values and build explanations
use serde_json::{Value, json};
// Import ordering and maps - Purpose: Compare numbers and look up facts
use std::cmp::Ordering;
// Import ordered maps - Purpose: Look up facts by name
use std::collections::BTreeMap;

// Derive the usual traits - Purpose: Truth values are copied and compared
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
// Define the three truth values - Purpose: Unknown is never treated as false
pub enum Truth { True, False, Unknown }

// Implement helpers on truth values - Purpose: Negation and naming
impl Truth {
    // Define a function called condition_evaluation_of with a flag - Purpose: Turn a plain answer into a truth value
    fn condition_evaluation_of(flag: bool) -> Truth { if flag { Truth::True } else { Truth::False } }
    // Define a function called condition_evaluation_word - Purpose: The word used in documents
    pub fn condition_evaluation_word(self) -> &'static str { match self { Truth::True => "true", Truth::False => "false", Truth::Unknown => "unknown" } }
}

// Define a function called condition_evaluation_fact_names with a condition and a list - Purpose: Collect every fact named, once each, in the order written
pub fn condition_evaluation_fact_names(condition: &Condition, names: &mut Vec<String>) {
    // Collect the names at this level - Purpose: Leaves name facts
    let found: Vec<&String> = match condition {
        // Arm for a comparison - Purpose: One fact
        Condition::Compare { fact, .. } => vec![fact],
        // Arm for a rise - Purpose: Two facts
        Condition::Rise { fact, earlier_fact, .. } => vec![fact, earlier_fact],
        // Arm for groups - Purpose: Recurse
        Condition::All(parts) | Condition::Any(parts) => { parts.iter().for_each(|part| condition_evaluation_fact_names(part, names)); vec![] }
        // Arm for not - Purpose: Recurse
        Condition::Not(inner) => { condition_evaluation_fact_names(inner, names); vec![] }
    };
    // Loop block: keep new names - Purpose: No repeats
    for name in found { if !names.contains(name) { names.push(name.clone()); } }
}

// Define a function called condition_evaluation_order with two values - Purpose: Compare numbers exactly when both are whole, and as decimals otherwise
fn condition_evaluation_order(left: &Value, right: &Value) -> Option<Ordering> {
    // Define reading a whole number - Purpose: Both signed and unsigned forms
    let whole = |value: &Value| value.as_i64().map(i128::from).or_else(|| value.as_u64().map(i128::from));
    // Conditional block: both whole - Purpose: No rounding
    if let (Some(first), Some(second)) = (whole(left), whole(right)) { return Some(first.cmp(&second)); }
    // Compare as decimals - Purpose: Fails for non-numbers
    left.as_f64()?.partial_cmp(&right.as_f64()?)
}

// Define a function called condition_evaluation_compare with a fact value, an operator and a wanted value - Purpose: Apply one operator, or say the types do not fit
fn condition_evaluation_compare(found: &Value, operator: Operator, wanted: &Value) -> Option<bool> {
    // Order the two numbers if they are numbers - Purpose: Used by every operator
    let order = condition_evaluation_order(found, wanted);
    // Decide equality for values of the same kind - Purpose: Text and flags
    let equal = match (found, wanted) { (Value::Bool(a), Value::Bool(b)) => Some(a == b), (Value::String(a), Value::String(b)) => Some(a == b), _ => order.map(|found_order| found_order == Ordering::Equal) };
    // Choose by operator - Purpose: Six comparisons
    match operator {
        // Arms for equality - Purpose: Same kind required
        Operator::Equals => equal,
        // Arm for not equals - Purpose: The opposite of equality
        Operator::NotEquals => equal.map(|same| !same),
        // Arms for order - Purpose: Numbers required
        Operator::AtLeast => order.map(Ordering::is_ge),
        // Arm for at most - Purpose: Less or equal
        Operator::AtMost => order.map(Ordering::is_le),
        // Arm for greater than - Purpose: Strictly more
        Operator::GreaterThan => order.map(Ordering::is_gt),
        // Arm for less than - Purpose: Strictly less
        Operator::LessThan => order.map(Ordering::is_lt),
    }
}

// Define a function called condition_evaluation_millionths with a number - Purpose: Whole millionths with halves rounded away from zero, so decimal rises are exact
fn condition_evaluation_millionths(number: f64) -> i128 { (number * 1_000_000.0).round() as i128 }

// Define a function called condition_evaluation_type_error with a fact name - Purpose: Name the fact that cannot be compared
fn condition_evaluation_type_error(name: &str) -> crate::error_model::TriageError { error_model_configuration(&format!("the fact {name} has a type that a rule cannot compare")) }

// Define a function called condition_evaluation_leaf with a condition and the usable facts - Purpose: Evaluate one comparison or rise
fn condition_evaluation_leaf(condition: &Condition, usable: &BTreeMap<String, Fact>) -> Outcome<Truth> {
    // Conditional block: choose by form - Purpose: Two leaf forms
    match condition {
        // Arm for a comparison - Purpose: Missing means unknown
        Condition::Compare { fact, operator, value } => {
            // Look up the fact - Purpose: Missing means unknown
            let Some(found) = usable.get(fact) else { return Ok(Truth::Unknown) };
            // Compare - Purpose: A type mismatch is an error
            condition_evaluation_compare(&found.value, *operator, value).map(Truth::condition_evaluation_of).ok_or_else(|| condition_evaluation_type_error(fact))
        }
        // Arm for a rise - Purpose: Both facts needed
        Condition::Rise { fact, earlier_fact, value } => {
            // Look up both - Purpose: Either missing means unknown
            let (Some(later), Some(earlier)) = (usable.get(fact), usable.get(earlier_fact)) else { return Ok(Truth::Unknown) };
            // Read the later number - Purpose: Required
            let later_number = later.value.as_f64().ok_or_else(|| condition_evaluation_type_error(fact))?;
            // Read the earlier number - Purpose: Required
            let earlier_number = earlier.value.as_f64().ok_or_else(|| condition_evaluation_type_error(earlier_fact))?;
            // Subtract in millionths - Purpose: Same answer on every platform
            let rise = condition_evaluation_millionths(later_number).saturating_sub(condition_evaluation_millionths(earlier_number));
            // Compare with the threshold - Purpose: At least
            Ok(Truth::condition_evaluation_of(rise >= condition_evaluation_millionths(*value)))
        }
        // Arm for groups - Purpose: Not leaves
        _ => condition_evaluation_evaluate(condition, usable),
    }
}

// Define a function called condition_evaluation_combine with part values and the deciding value - Purpose: The three-valued rule shared by all_of and any_of
fn condition_evaluation_combine(parts: &[Truth], deciding: Truth) -> Truth {
    // Conditional block: the deciding value wins, then unknown - Purpose: Ignorance only matters when nothing decides
    if parts.contains(&deciding) { deciding } else if parts.contains(&Truth::Unknown) { Truth::Unknown } else if deciding == Truth::True { Truth::False } else { Truth::True }
}

// Define a function called condition_evaluation_evaluate with a condition and the usable facts - Purpose: Three-valued evaluation that looks at every part, so type errors do not depend on order
pub fn condition_evaluation_evaluate(condition: &Condition, usable: &BTreeMap<String, Fact>) -> Outcome<Truth> {
    // Define evaluating a list - Purpose: Every part is evaluated
    let all_parts = |parts: &[Condition]| parts.iter().map(|part| condition_evaluation_evaluate(part, usable)).collect::<Outcome<Vec<Truth>>>();
    // Conditional block: choose by form - Purpose: Groups then leaves
    Ok(match condition {
        // Arm for all of - Purpose: A false part decides
        Condition::All(parts) => condition_evaluation_combine(&all_parts(parts)?, Truth::False),
        // Arm for any of - Purpose: A true part decides
        Condition::Any(parts) => condition_evaluation_combine(&all_parts(parts)?, Truth::True),
        // Arm for not - Purpose: Unknown stays unknown
        Condition::Not(inner) => match condition_evaluation_evaluate(inner, usable)? { Truth::True => Truth::False, Truth::False => Truth::True, Truth::Unknown => Truth::Unknown },
        // Arm for leaves - Purpose: Comparisons
        leaf => condition_evaluation_leaf(leaf, usable)?,
    })
}

// Define a function called condition_evaluation_text with a condition - Purpose: One readable line for a condition
pub fn condition_evaluation_text(condition: &Condition) -> String {
    // Define joining parts - Purpose: Groups list their parts
    let join = |parts: &[Condition]| parts.iter().map(condition_evaluation_text).collect::<Vec<_>>().join(", ");
    // Conditional block: choose by form - Purpose: One spelling each
    match condition {
        // Arm for a comparison - Purpose: Fact operator value
        Condition::Compare { fact, operator, value } => format!("{fact} {} {value}", match operator { Operator::Equals => "equals", Operator::NotEquals => "not_equals", Operator::AtLeast => "at_least", Operator::AtMost => "at_most", Operator::GreaterThan => "greater_than", Operator::LessThan => "less_than" }),
        // Arm for a rise - Purpose: Both facts
        Condition::Rise { fact, earlier_fact, value } => format!("{fact} increased_by_at_least {value} over {earlier_fact}"),
        // Arm for all of - Purpose: Parts
        Condition::All(parts) => format!("all_of({})", join(parts)),
        // Arm for any of - Purpose: Parts
        Condition::Any(parts) => format!("any_of({})", join(parts)),
        // Arm for not - Purpose: One part
        Condition::Not(inner) => format!("not({})", condition_evaluation_text(inner)),
    }
}

// Define a function called condition_evaluation_fact_entry with a name and the selection - Purpose: Say whether a fact was used, missing or rejected
fn condition_evaluation_fact_entry(name: &str, selection: &Selection) -> Value {
    // Conditional block: a usable fact shows its value, time and source - Purpose: The reader can check it
    if let Some(fact) = selection.usable.get(name) { return json!({"name": name, "status": "used", "value": fact.value, "observed_at": fact.observed_text, "source": fact.source}); }
    // Return the reason otherwise - Purpose: Rejected or simply absent
    match selection.rejected.get(name) { Some((reason, observed)) => json!({"name": name, "status": reason, "observed_at": observed}), None => json!({"name": name, "status": "missing"}) }
}

// Define a function called condition_evaluation_trace with a condition and the selection - Purpose: Show every part with its truth value and the facts behind it
pub fn condition_evaluation_trace(condition: &Condition, selection: &Selection) -> Outcome<Value> {
    // Find the inner parts - Purpose: Leaves have none
    let inner: Vec<&Condition> = match condition { Condition::All(parts) | Condition::Any(parts) => parts.iter().collect(), Condition::Not(part) => vec![part], _ => vec![] };
    // Name the facts of a leaf - Purpose: Groups leave this to their parts
    let mut names = Vec::new();
    // Conditional block: only leaves list facts - Purpose: No repetition
    if inner.is_empty() { condition_evaluation_fact_names(condition, &mut names); }
    // Trace the parts - Purpose: Recurse
    let parts = inner.into_iter().map(|part| condition_evaluation_trace(part, selection)).collect::<Outcome<Vec<Value>>>()?;
    // Return this node - Purpose: Text, value, facts and parts
    Ok(json!({"text": condition_evaluation_text(condition), "truth_value": condition_evaluation_evaluate(condition, &selection.usable)?.condition_evaluation_word(), "facts": names.iter().map(|name| condition_evaluation_fact_entry(name, selection)).collect::<Vec<_>>(), "parts": parts}))
}
