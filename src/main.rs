// Import the library pieces - Purpose: The program only wires the library to the process
use operation_fingerprint::clock::SystemClock;
// Import command_line_execute from operation_fingerprint - Purpose: Make the named items usable in this file
use operation_fingerprint::command_line::command_line_execute;
// Import LocalStorage from operation_fingerprint - Purpose: Make the named items usable in this file
use operation_fingerprint::storage_adapter::LocalStorage;

// Define the main function - Purpose: Run the library on a large stack and exit with its code
fn main() {
    // Collect the arguments - Purpose: Pass them to the library
    let argv: Vec<String> = std::env::args().collect();
    // Silence the default panic message - Purpose: Never print a stack trace by default
    std::panic::set_hook(Box::new(|_| {}));
    // Run on a thread with a large stack - Purpose: Deeply nested but permitted input must not overflow the stack
    let handle = std::thread::Builder::new().stack_size(256 * 1024 * 1024).spawn(move || command_line_execute(&argv, &LocalStorage, &SystemClock, &mut std::io::stdout(), &mut std::io::stderr()));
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
