// Import the library pieces - Purpose: The program only wires the library to the process
use operation_fingerprint::clock::SystemClock;
// Import command_line_execute from operation_fingerprint - Purpose: Make the named items usable in this file
use operation_fingerprint::command_line::command_line_execute;

// Apply the attribute below to the next item - Purpose: Build this version only when a cloud feature is chosen
#[cfg(feature = "cloud_storage")]
// Define a function called main_run with the arguments - Purpose: Serve every location form through the cloud adapter and return the exit code
fn main_run(argv: &[String]) -> i32 {
    // Create the adapter - Purpose: It uses each platform's standard credential search and handles local paths exactly as before
    let storage = match operation_fingerprint::cloud_storage::CloudStorage::cloud_storage_new(Box::new(operation_fingerprint::cloud_storage::EnvironmentStoreFactory)) {
        // Arm for success - Purpose: Use the adapter
        Ok(found) => found,
        // Arm for failure - Purpose: Exit code three with the short message
        Err(error) => { eprintln!("operation_fingerprint: {}", error.message); return 3; }
    };
    // Run with the cloud adapter - Purpose: The same library call as the default build
    command_line_execute(argv, &storage, &SystemClock, &mut std::io::stdout(), &mut std::io::stderr())
}

// Apply the attribute below to the next item - Purpose: Build this version only when no cloud feature is chosen
#[cfg(not(feature = "cloud_storage"))]
// Define a function called main_run with the arguments - Purpose: Use only the local adapter so the default build gains nothing new
fn main_run(argv: &[String]) -> i32 {
    // Run with the local adapter - Purpose: The same behavior as version 0.1.0
    command_line_execute(argv, &operation_fingerprint::storage_adapter::LocalStorage, &SystemClock, &mut std::io::stdout(), &mut std::io::stderr())
}

// Define the main function - Purpose: Run the library on a large stack and exit with its code
fn main() {
    // Collect the arguments - Purpose: Pass them to the library
    let argv: Vec<String> = std::env::args().collect();
    // Silence the default panic message - Purpose: Never print a stack trace by default
    std::panic::set_hook(Box::new(|_| {}));
    // Run on a thread with a large stack - Purpose: Deeply nested but permitted input must not overflow the stack
    let handle = std::thread::Builder::new().stack_size(256 * 1024 * 1024).spawn(move || main_run(&argv));
    // Conditional block: choose by how the thread ended - Purpose: A crash becomes exit code four with a short message
    let code = match handle.map(|running| running.join()) {
        // Arm for a normal finish - Purpose: Use its code
        Ok(Ok(code)) => code,
        // Arm for a crash or a failure to start - Purpose: Exit code four
        _ => { eprintln!("operation_fingerprint: internal error: the program stopped unexpectedly; rerun with RUST_BACKTRACE=1 for details"); 4 }
    };
    // Exit with the code - Purpose: Report the result to the shell
    std::process::exit(code);
}
