//! `eon`: tools and guides for making educational films, games and labs with an AI agent.
mod api;
mod config;
mod guide;
mod job;
mod media;
mod skills;

use clap::{Parser, Subcommand};
use std::process::ExitCode;

/// Errors are written for the person or agent running the command.
pub type Result<T> = std::result::Result<T, String>;

#[derive(Parser)]
#[command(name = "eon", version, about = "Make educational films, games and labs with your AI agent")]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
#[allow(clippy::large_enum_variant)] // Made once, at the start.
enum Command {
    /// Read how to do one step. Without a topic, list the topics
    Guide { topic: Option<String> },
    /// Make video, speech, music and sound effects
    #[command(subcommand)]
    Media(media::Command),
    /// Add the EonMakers skill to Codex, Claude Code or agy
    #[command(subcommand)]
    Skills(skills::Command),
}

fn main() -> ExitCode {
    let outcome = match Cli::parse().command {
        Command::Guide { topic } => guide::run(topic.as_deref()),
        Command::Media(command) => media::run(command),
        Command::Skills(command) => skills::run(command),
    };
    match outcome {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("eon: {message}");
            ExitCode::FAILURE
        }
    }
}
