//! `eon`: tools and guides for making educational films, games and labs with an AI agent.
mod api;
mod builder;
mod art;
mod browser;
mod character;
mod config;
mod cut;
mod ffmpeg;
mod flash;
mod film;
mod guide;
mod job;
mod lab;
mod letter;
mod library;
mod login;
mod media;
mod model;
mod motion;
mod picture;
mod setup;
mod skills;
mod web;
mod preview;
mod work;

use clap::{Parser, Subcommand};
use std::process::ExitCode;

/// Errors are written for the person or agent running the command.
pub type Result<T> = std::result::Result<T, String>;

/// What was released, also on a beta.
pub const VERSION: &str = match option_env!("EON_BUILD_VERSION") { Some(version) => version, None => env!("CARGO_PKG_VERSION") };

#[derive(Parser)]
#[command(name = "eon", version = VERSION, about = "Make educational films, games and labs with your AI agent")]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
#[allow(clippy::large_enum_variant)] // Made once, at the start.
enum Command {
    /// Connect this computer with your approval on EonMakers
    Login(login::Options),
    /// Show the source of your settings without displaying a key
    AuthStatus,
    /// Forget this computer's saved key without revoking it
    Logout,
    /// Read how to do one step. Without a topic, list the topics
    Guide { topic: Option<String> },
    /// Make video, speech, music and sound effects
    #[command(subcommand)]
    Media(media::Command),
    /// Make a film of several clips: plan it, review it, make the clips, join and finish them
    #[command(subcommand)]
    Film(film::Command),
    /// Make an explainer video from moving graphics or a whiteboard, with a voice, music and sounds
    #[command(subcommand)]
    Motion(motion::Command),
    /// Start, play and check an interactive lab
    #[command(subcommand)]
    Lab(lab::Command),
    /// Build or refine a rigged 3D character
    #[command(subcommand)]
    Character(character::Command),
    /// Build a 3D model from a short description, measured from a video or photos
    #[command(subcommand)]
    Model(model::Command),
    /// Find finished models, textures and sounds to use again
    #[command(subcommand)]
    Library(library::Command),
    /// Find published works, and contribute your own
    #[command(subcommand)]
    Work(work::Command),
    /// Delete parts of a video on a page in the browser
    Cut(cut::Options),
    /// See or stop the pages that eon has open in the browser
    #[command(subcommand)]
    Web(web::Command),
    /// See or install the programs that eon works with: ffmpeg, and Godot or Blender for 3D models
    Setup(setup::Options),
    /// Add the EonMakers skill to Codex, Claude Code or agy
    #[command(subcommand)]
    Skills(skills::Command),
}

fn main() -> ExitCode {
    let outcome = match Cli::parse().command {
        Command::Login(_) | Command::Logout | Command::AuthStatus | Command::Motion(_) | Command::Cut(_) | Command::Setup(_) | Command::Skills(_) | Command::Work(_) | Command::Web(_) | Command::Model(model::Command::Run { .. })
            if std::env::var_os("NTENSE_BUILDER_SOCKET").is_some() => Err("Unavailable in the cloud. Use media motion, media build or the builder helper.".into()),
        Command::Guide { topic } => guide::run(topic.as_deref()),
        Command::Login(options) => login::login(options),
        Command::Logout => login::logout(),
        Command::AuthStatus => config::status(),
        Command::Media(command) => media::run(command),
        Command::Film(command) => film::run(command),
        Command::Motion(command) => motion::run(command),
        Command::Lab(command) => lab::run(command),
        Command::Character(command) => character::run(command),
        Command::Model(command) => model::run(command),
        Command::Library(command) => library::run(command),
        Command::Work(command) => work::run(command),
        Command::Cut(options) => cut::run(options),
        Command::Web(command) => web::run(command),
        Command::Setup(options) => setup::run(options),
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
