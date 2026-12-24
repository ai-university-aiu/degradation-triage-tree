// Import the option parser - Purpose: Subcommands and options
use clap::{Args, Parser, Subcommand, ValueEnum};
// Import the hashing - Purpose: Hashes of both documents
use crate::canonical_hashing::canonical_hashing_hash;
// Import the clock - Purpose: Used only without an evaluation time
use crate::clock::Clock;
// Import evaluation tracing - Purpose: The explain command
use crate::condition_evaluation::condition_evaluation_trace;
// Import document loading - Purpose: Bounded strict reading
use crate::document_reading::document_reading_load;
// Import the error model - Purpose: Exit codes and error documents
use crate::error_model::*;
// Import the facts reader - Purpose: Checking and age selection
use crate::facts_reading::{Selection, facts_reading_instant, facts_reading_parse, facts_reading_select};
// Import the location parser - Purpose: Protect the inputs from being overwritten
use crate::location::{Platform, location_parse};
// Import the rules reader - Purpose: Checking
use crate::rules_reading::{Problem, RulesFile, rules_reading_check};
// Import the text form - Purpose: Sentences for people
use crate::report_text::{report_text_clean, report_text_explanation, report_text_json, report_text_report, report_text_validation};
// Import the writer - Purpose: The published documents
use crate::report_writing::*;
// Import the storage trait - Purpose: The only door to files
use crate::storage_adapter::StorageAdapter;
// Import the decision - Purpose: The verdict
use crate::verdict_decision::verdict_decision_decide;
// Import JSON values - Purpose: Documents
use serde_json::{Value, json};
// Import writing - Purpose: Output streams are passed in
use std::io::Write;
// Import dates - Purpose: The evaluation time
use time::{OffsetDateTime, format_description::well_known::Rfc3339};

// Derive the option parser - Purpose: The published command-line contract
#[derive(Parser)]
// Name the program - Purpose: Shown in help
#[command(name = "degradation_triage_tree", version, about = "Names the likely cause of a degraded model from recorded facts and visible ordered rules.")]
// Define the top level - Purpose: One subcommand is required
struct Settings { #[command(subcommand)] command: Command }

// Derive the subcommands - Purpose: Three commands
#[derive(Subcommand)]
// Keep whole-word snake case names - Purpose: The documented spelling
#[command(rename_all = "snake_case")]
// Define the commands - Purpose: Evaluate, explain and validate
enum Command {
    /// Apply every rule to the facts and write the report
    // Command evaluate - Purpose: The inputs and the common options
    Evaluate { #[command(flatten)] inputs: Inputs, #[command(flatten)] common: Common },
    /// Show every part of one rule with its truth value and facts
    // Command explain - Purpose: Also names the rule
    Explain { #[command(flatten)] inputs: Inputs, #[arg(long = "rule_id")] rule_id: String, #[command(flatten)] common: Common },
    /// Check a rules file and list every problem
    // Command validate_rules - Purpose: Needs only a rules file
    ValidateRules { #[arg(long)] rules: String, #[command(flatten)] common: Common },
}

// Derive the input options - Purpose: Shared by evaluate and explain
#[derive(Args)]
// Define the input options - Purpose: Where the files are and when to judge them
struct Inputs {
    /// Location of the facts file
    // Field for the facts option - Purpose: Required input
    #[arg(long)] facts: String,
    /// Location of the rules file
    // Field for the rules option - Purpose: Required input
    #[arg(long)] rules: String,
    /// Evaluation time such as 2026-12-24T00:00:00Z; the current time when absent
    // Field for the as_of option - Purpose: Makes a run repeatable
    #[arg(long = "as_of")] as_of: Option<String>,
}

// Derive the common options - Purpose: Shared by every command
#[derive(Args)]
// Define the common options - Purpose: Output form, place and the rules gate
struct Common {
    /// Output form
    // Field for the format option - Purpose: JSON unless asked otherwise
    #[arg(long, value_enum, default_value = "json")] format: Format,
    /// Location to write to instead of the screen
    // Field for the out option - Purpose: Optional destination
    #[arg(long)] out: Option<String>,
    /// Fail when the hash of the rules file differs from this one
    // Field for the gate option - Purpose: Detect changed rules
    #[arg(long = "expected_rules_hash")] expected_rules_hash: Option<String>,
}

// Derive the format choice - Purpose: Two output forms
#[derive(Clone, Copy, ValueEnum)]
// Define the output forms - Purpose: Machine or person
enum Format { Json, Text }

// Define the structure of what every command needs - Purpose: Keep signatures short
struct World<'a> { storage: &'a dyn StorageAdapter, clock: &'a dyn Clock }

// Define the structure of a finished command - Purpose: The bytes to write and the exit code
struct Finished { text: String, code: i32 }

// Define the structure of prepared inputs - Purpose: Checked rules, usable facts and the run stamp
struct Prepared { rules: RulesFile, selection: Selection, stamp: RunStamp }

// Define a function called command_line_problems with a file kind and its problems - Purpose: A schema error that names every problem
fn command_line_problems(kind: &str, problems: &[Problem]) -> TriageError {
    // Start with the first problem - Purpose: A readable message
    let first = problems.first().map(|item| format!("{} at {}: {}", item.problem, item.location, item.message)).unwrap_or_default();
    // Build the error - Purpose: Exit code two
    let mut error = error_model_configuration(&format!("the {kind} file is not valid; {first}"));
    // Attach every problem - Purpose: Fix them all at once
    error.details = report_writing_validation(problems, "")["problems"].clone();
    // Return the error - Purpose: Done
    error
}

// Define a function called command_line_gate with the expected and actual hash - Purpose: Fail when the rules changed
fn command_line_gate(expected: &Option<String>, actual: &str) -> Outcome<()> {
    // Conditional block: no expectation or a match passes - Purpose: The gate is optional
    let Some(wanted) = expected.as_ref().filter(|wanted| wanted.as_str() != actual) else { return Ok(()) };
    // Build the finding - Purpose: Exit code one
    let mut error = error_model_finding("rules_hash_mismatch: the rules file differs from the expected one");
    // Attach both hashes - Purpose: Show what changed
    error.details = json!([{"expected": wanted, "actual": actual}]);
    // Return the finding - Purpose: No report is written
    Err(error)
}

// Define a function called command_line_evaluation_time with the option and the world - Purpose: Use the given time or ask the clock
fn command_line_evaluation_time(as_of: &Option<String>, world: &World) -> Outcome<OffsetDateTime> {
    // Conditional block: choose the source - Purpose: The clock is asked only when needed
    match as_of { Some(text) => facts_reading_instant(text).ok_or_else(|| error_model_configuration("as_of must be a date and time with an offset, such as 2026-12-24T00:00:00Z")), None => Ok(world.clock.clock_now()) }
}

// Define a function called command_line_prepare with the inputs, the gate and the world - Purpose: Load, check and select for evaluate and explain
fn command_line_prepare(inputs: &Inputs, common: &Common, world: &World) -> Outcome<Prepared> {
    // Load both documents - Purpose: Rules first
    let (rules_document, facts_document) = (document_reading_load(&inputs.rules, world.storage)?, document_reading_load(&inputs.facts, world.storage)?);
    // Check the rules - Purpose: Before the facts are judged
    let rules = rules_reading_check(&rules_document).map_err(|problems| command_line_problems("rules", &problems))?;
    // Check the facts - Purpose: Structure, types and times
    let facts = facts_reading_parse(&facts_document).map_err(|problems| command_line_problems("facts", &problems))?;
    // Hash the rules - Purpose: Recorded and gated
    let rules_hash = canonical_hashing_hash(&rules_document);
    // Apply the gate - Purpose: Changed rules stop here
    command_line_gate(&common.expected_rules_hash, &rules_hash)?;
    // Choose the time - Purpose: Given or current
    let now = command_line_evaluation_time(&inputs.as_of, world)?;
    // Select the facts - Purpose: Age limit
    let selection = facts_reading_select(&facts, now, rules.maximum_fact_age_days);
    // Write the time as text - Purpose: Recorded in universal time
    let as_of = now.format(&Rfc3339).map_err(|_| error_model_internal("the evaluation time could not be written"))?;
    // Return everything - Purpose: Ready to decide
    Ok(Prepared { stamp: RunStamp { model_name: facts.model_name, as_of, rules_hash, facts_hash: canonical_hashing_hash(&facts_document) }, rules, selection })
}

// Define a function called command_line_render with a document, a format and a text printer - Purpose: Canonical JSON with one line ending, or sentences
fn command_line_render(document: &Value, format: Format, printer: fn(&Value) -> String) -> String {
    // Conditional block: choose the form - Purpose: Same content either way
    match format { Format::Json => report_text_json(document) + "\n", Format::Text => printer(document) }
}

// Define a function called command_line_evaluate with prepared inputs and the format - Purpose: Decide and print
fn command_line_evaluate(prepared: &Prepared, format: Format) -> Outcome<Finished> {
    // Decide - Purpose: Rank and choose the verdict
    let decision = verdict_decision_decide(&prepared.rules.rules, &prepared.selection.usable)?;
    // Build the report - Purpose: Published fields
    let report = report_writing_report(&decision, &prepared.selection, &prepared.stamp);
    // Return the text and code - Purpose: Only a single cause is success
    Ok(Finished { text: command_line_render(&report, format, report_text_report), code: i32::from(decision.verdict != "single_cause") })
}

// Define a function called command_line_explain with prepared inputs, a rule name and the format - Purpose: Show one rule in full
fn command_line_explain(prepared: &Prepared, rule_id: &str, format: Format) -> Outcome<Finished> {
    // Find the rule - Purpose: An unknown name is a configuration error
    let rule = prepared.rules.rules.iter().find(|rule| rule.rule_id == rule_id).ok_or_else(|| error_model_configuration(&format!("there is no rule with rule_id {rule_id}")))?;
    // Trace it - Purpose: Every part
    let trace = condition_evaluation_trace(&rule.condition, &prepared.selection)?;
    // Return the explanation - Purpose: Explaining is success
    Ok(Finished { text: command_line_render(&report_writing_explanation(rule, trace, &prepared.stamp), format, report_text_explanation), code: 0 })
}

// Define a function called command_line_validate with a rules location, the options and the world - Purpose: List every problem in a rules file
fn command_line_validate(location: &str, common: &Common, world: &World) -> Outcome<Finished> {
    // Load the file - Purpose: Bad JSON and repeated keys stop here
    let document = document_reading_load(location, world.storage)?;
    // Check it - Purpose: Collect the problems
    let problems = rules_reading_check(&document).err().unwrap_or_default();
    // Hash it - Purpose: The team records this value for the gate
    let rules_hash = canonical_hashing_hash(&document);
    // Conditional block: the gate applies to valid files - Purpose: Invalidity is reported first
    if problems.is_empty() { command_line_gate(&common.expected_rules_hash, &rules_hash)?; }
    // Return the report - Purpose: Two when invalid
    Ok(Finished { text: command_line_render(&report_writing_validation(&problems, &rules_hash), common.format, report_text_validation), code: if problems.is_empty() { 0 } else { 2 } })
}

// Define a function called command_line_same_place with two locations - Purpose: Notice an output that would replace an input, also through another spelling of a local path
fn command_line_same_place(first: &str, second: &str) -> bool {
    // Define the object a cloud address names - Purpose: The two Azure forms differ only in the account
    let object = |text: &str| location_parse(text).ok().filter(|location| location.platform != Platform::Local).map(|location| (location.platform, location.container, location.path));
    // Conditional block: two cloud addresses of one object - Purpose: Refuse rather than guess the account
    if object(first).is_some() && object(first) == object(second) { return true; }
    // Define resolving a local path - Purpose: Only existing local files resolve
    let resolve = |text: &str| location_parse(text).ok().filter(|location| location.platform == Platform::Local).and_then(|_| std::fs::canonicalize(text).ok());
    // Compare the text, then the resolved files - Purpose: Either match refuses
    first == second || matches!((resolve(first), resolve(second)), (Some(a), Some(b)) if a == b)
}

// Define a function called command_line_dispatch with the settings, the world and the output stream - Purpose: Run one command and deliver its output
fn command_line_dispatch(settings: Settings, world: &World, output: &mut dyn Write) -> Outcome<i32> {
    // Gather the options and input names - Purpose: The output may not replace an input
    let (common, input_names): (&Common, Vec<&String>) = match &settings.command { Command::Evaluate { inputs, common } | Command::Explain { inputs, common, .. } => (common, vec![&inputs.facts, &inputs.rules]), Command::ValidateRules { rules, common } => (common, vec![rules]) };
    // Conditional block: refuse to overwrite an input - Purpose: Nothing flows back to the inputs
    if let Some(out) = &common.out && input_names.iter().any(|name| command_line_same_place(out, name)) { return Err(error_model_configuration("the out location names an input file")); }
    // Run the command - Purpose: Each returns text and a code
    let finished = match &settings.command {
        // Arm for evaluate - Purpose: The report
        Command::Evaluate { inputs, common } => command_line_evaluate(&command_line_prepare(inputs, common, world)?, common.format)?,
        // Arm for explain - Purpose: One rule
        Command::Explain { inputs, rule_id, common } => command_line_explain(&command_line_prepare(inputs, common, world)?, rule_id, common.format)?,
        // Arm for validate_rules - Purpose: The check
        Command::ValidateRules { rules, common } => command_line_validate(rules, common, world)?,
    };
    // Conditional block: deliver to a location or the screen - Purpose: A failed write is exit three
    match &common.out { Some(out) => world.storage.storage_adapter_write_bytes(out, finished.text.as_bytes())?, None => output.write_all(finished.text.as_bytes()).and_then(|_| output.flush()).map_err(|_| error_model_unreadable("cannot write to standard output"))? }
    // Return the code - Purpose: The gate
    Ok(finished.code)
}

// Define a function called command_line_report_error with an error and the error stream - Purpose: Write the error document and give its exit code
pub fn command_line_report_error(failure: &TriageError, error: &mut dyn Write) -> i32 {
    // Write the document - Purpose: A closed error stream changes nothing about the code
    let _ = writeln!(error, "{}", report_text_json(&error_model_document(failure)));
    // Return the code - Purpose: By kind
    error_model_exit_code(failure.kind)
}

// Define a function called command_line_run with arguments, storage, clock and streams - Purpose: The whole program, returning the exit code
pub fn command_line_run(arguments: &[String], storage: &dyn StorageAdapter, clock: &dyn Clock, output: &mut dyn Write, error: &mut dyn Write) -> i32 {
    // Parse the arguments - Purpose: Help and version are successes
    let settings = match Settings::try_parse_from(arguments) {
        // Arm for good arguments - Purpose: Continue
        Ok(settings) => settings,
        // Arm for help, version and mistakes - Purpose: Print and end
        Err(problem) => {
            // Conditional block: help and version go to the output - Purpose: Exit zero
            if problem.exit_code() == 0 { let _ = write!(output, "{}", problem.render()); return 0; }
            // Report the mistake - Purpose: Exit two, with control characters made harmless
            return command_line_report_error(&error_model_configuration(&report_text_clean(problem.to_string().lines().next().unwrap_or("bad arguments"))), error);
        }
    };
    // Run while catching defects - Purpose: A panic becomes exit code four
    let outcome = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| command_line_dispatch(settings, &World { storage, clock }, output)));
    // Choose the code - Purpose: Success, failure or defect
    match outcome { Ok(Ok(code)) => code, Ok(Err(failure)) => command_line_report_error(&failure, error), Err(_) => command_line_report_error(&error_model_internal("the program hit an internal defect"), error) }
}
