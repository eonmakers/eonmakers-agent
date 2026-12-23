//! `eon`: tools and guides for making educational films, games and labs with an AI agent.
mod api;
mod config;
mod cut;
mod ffmpeg;
mod guide;
mod job;
mod media;
mod skills;
mod web;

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
    /// Delete parts of a video on a page in the browser
    Cut(cut::Options),
    /// See or stop the pages that eon has open in the browser
    #[command(subcommand)]
    Web(web::Command),
    /// Add the EonMakers skill to Codex, Claude Code or agy
    #[command(subcommand)]
    Skills(skills::Command),
}

fn main() -> ExitCode {
    let outcome = match Cli::parse().command {
        Command::Guide { topic } => guide::run(topic.as_deref()),
        Command::Media(command) => media::run(command),
        Command::Cut(options) => cut::run(options),
        Command::Web(command) => web::run(command),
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

#[cfg(test)]
#[test]
fn every_command_is_well_formed() {
    <Cli as clap::CommandFactory>::command().debug_assert();
}
