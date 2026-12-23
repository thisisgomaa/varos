//! Integration tests: one test binary for the crate, one module per area.
// Unwrapping and panicking on failure is fine here, unlike in shipped code (AGENTS.md › Robustness).
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

/// `std::process::Command` for the CLI, with a settings folder of the test run's own: no test reads
/// or writes the developer's real one.
struct Command;

impl Command {
    #[allow(clippy::new_ret_no_self)]
    fn new(program: &str) -> std::process::Command {
        let mut command = std::process::Command::new(program);
        command.env("VECTORCRAFT_CONFIG_DIR", std::env::temp_dir().join(format!("vectorcraft-cli-settings-{}", std::process::id())));
        command
    }
}

mod cli;
mod fileio;
mod mcp_e2e;
mod varos_live; // Varos
