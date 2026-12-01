use std::process::ExitCode;

/// With no arguments, serve the application. With a command, such as `schedule:run`,
/// `schedule:work`, or `schedule:list`, run it.
fn main() -> ExitCode {
    app::configure().run()
}
