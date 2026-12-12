use clap::Parser;

/// Switch Claude Desktop and Claude Code between accounts.
#[derive(Parser)]
#[command(name = "yeehaw", version, about)]
struct Cli {}

fn main() {
    Cli::parse();
}
