// Import condition evaluation - Purpose: Each rule is evaluated
use crate::condition_evaluation::{Truth, condition_evaluation_evaluate, condition_evaluation_fact_names};
// Import the error type - Purpose: Type errors pass through
use crate::error_model::Outcome;
// Import the facts - Purpose: Rules read usable facts
use crate::facts_reading::Fact;
// Import the rules - Purpose: What is ranked
use crate::rules_reading::Rule;
// Import ordered collections - Purpose: Distinct causes and fact lookup
use std::collections::{BTreeMap, BTreeSet};

// Define a rule that could not be evaluated - Purpose: Whether it blocks and what was missing
pub struct NotEvaluable<'a> { pub rule: &'a Rule, pub blocking: bool, pub missing_facts: Vec<String> }

// Define the decision - Purpose: Every rule considered, the verdict, ranked rules and unevaluable rules
pub struct Decision<'a> { pub considered: &'a [Rule], pub verdict: &'static str, pub fired: Vec<&'a Rule>, pub not_evaluable: Vec<NotEvaluable<'a>> }

// Define a function called verdict_decision_decide with the rules and the usable facts - Purpose: Rank the fired rules and choose the verdict by the written order of checks
pub fn verdict_decision_decide<'a>(rules: &'a [Rule], usable: &BTreeMap<String, Fact>) -> Outcome<Decision<'a>> {
    // Create the two lists - Purpose: Fired and unknown
    let (mut fired, mut unknown) = (Vec::new(), Vec::new());
    // Loop block: each rule in file order - Purpose: Evaluate it
    for rule in rules {
        // Choose by truth value - Purpose: False rules are dropped
        match condition_evaluation_evaluate(&rule.condition, usable)? { Truth::True => fired.push(rule), Truth::Unknown => unknown.push(rule), Truth::False => {} }
    }
    // Sort by standing, keeping file order among equals - Purpose: The ranked list
    fired.sort_by_key(|rule| rule.standing);
    // Find the best standing - Purpose: Nothing fired means every standing matters
    let best = fired.first().map_or(u64::MAX, |rule| rule.standing);
    // Collect the leading causes - Purpose: Distinct names at the best standing
    let leading: BTreeSet<&str> = fired.iter().filter(|rule| rule.standing == best).map(|rule| rule.cause_class.as_str()).collect();
    // Mark each unknown rule - Purpose: It blocks when it could change the answer
    let not_evaluable: Vec<NotEvaluable> = unknown.into_iter().map(|rule| {
        // Decide blocking - Purpose: Strong enough and naming another cause
        let blocking = rule.blocks && rule.standing <= best && !(leading.len() == 1 && leading.contains(rule.cause_class.as_str()));
        // Collect the named facts - Purpose: Find the missing ones
        let mut names = Vec::new();
        // Collect - Purpose: In written order
        condition_evaluation_fact_names(&rule.condition, &mut names);
        // Keep the unusable ones - Purpose: What the team needs to record
        names.retain(|name| !usable.contains_key(name));
        // Return the entry - Purpose: Done
        NotEvaluable { rule, blocking, missing_facts: names }
    // Collect the entries - Purpose: In file order
    }).collect();
    // Choose the verdict - Purpose: The first line that applies
    let verdict = if leading.len() > 1 { "ambiguous" } else if not_evaluable.iter().any(|entry| entry.blocking) { "incomplete" } else if fired.is_empty() { "no_cause_found" } else { "single_cause" };
    // Return the decision - Purpose: Done
    Ok(Decision { considered: rules, verdict, fired, not_evaluable })
}
