// Import the clock - Purpose: The real program uses the current time
use degradation_triage_tree::clock::SystemClock;
// Import the program entry - Purpose: All behaviour lives in the library
use degradation_triage_tree::command_line::command_line_run;

// Define a function called main_open_and_run with arguments - Purpose: Choose the storage adapter the build offers and run the command
fn main_open_and_run(arguments: &[String]) -> i32 {
    // Lock the streams - Purpose: Output is written once
    let (mut output, mut error) = (std::io::stdout().lock(), std::io::stderr().lock());
    // Build the cloud adapter when the feature is on - Purpose: Cloud addresses then work
    #[cfg(feature = "cloud_storage")]
    // Choose the outcome of opening - Purpose: A runtime that cannot start is reported
    match degradation_triage_tree::cloud_storage::CloudStorage::cloud_storage_new(Box::new(degradation_triage_tree::cloud_storage::EnvironmentStoreFactory)) {
        // Arm for success - Purpose: Run with cloud support
        Ok(storage) => command_line_run(arguments, &storage, &SystemClock, &mut output, &mut error),
        // Arm for failure - Purpose: Report it as an internal error
        Err(failure) => degradation_triage_tree::command_line::command_line_report_error(&failure, &mut error),
    }
    // Run with local files only otherwise - Purpose: The default build
    #[cfg(not(feature = "cloud_storage"))]
    // Run the command - Purpose: Local adapter
    command_line_run(arguments, &degradation_triage_tree::storage_adapter::LocalStorage, &SystemClock, &mut output, &mut error)
}

// Define the main function - Purpose: Hand the arguments to the library and end with its exit code
fn main() {
    // Collect the arguments, replacing broken characters - Purpose: A strange argument must not crash the program
    let arguments: Vec<String> = std::env::args_os().map(|text| text.to_string_lossy().into_owned()).collect();
    // Silence the default panic message - Purpose: A defect is reported as an error document instead
    std::panic::set_hook(Box::new(|_| {}));
    // Run and end - Purpose: The exit code is the gate
    std::process::exit(main_open_and_run(&arguments));
}
