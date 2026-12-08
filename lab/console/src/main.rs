//! `rrflow-lab-console`: see `rrflow_lab_console::command::USAGE`.

fn main() {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    if let Err(error) = rrflow_lab_console::command::main(&arguments) {
        eprintln!("rrflow-lab-console: {error}");
        std::process::exit(match error {
            rrflow_lab_console::error::Error::Usage(_) => 2,
            _ => 1,
        });
    }
}
