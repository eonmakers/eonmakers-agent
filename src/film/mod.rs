//! `eon film`: plan a film, check the plan, and review it as a mockup before any video is made.
mod assemble;
mod finish;
pub mod inspect;
mod mockup;
mod notes;
pub mod plan;
mod prompt;
mod render;
pub mod schema;
pub mod sound;
mod storyboard;
pub mod takes;
pub mod words;

use crate::web::{self, real, text};
use crate::{Result, ffmpeg};
use clap::{Args, Subcommand};
use plan::{Plan, count};
use serde_json::json;
use std::path::{Path, PathBuf};

#[derive(Subcommand)]
pub enum Command {
    /// List the fields a plan can hold
    Fields {
        /// Only one part, such as music or clips.shots
        part: Option<String>,
    },
    /// Check a plan and list what to fix or reconsider
    Check { plan: PathBuf },
    /// Write a plan as a storyboard to read, with each clip's prompt
    Storyboard(Storyboard),
    /// Make a plan's voices and score, and show the film over still pictures
    Mockup(Mockup),
    /// Open a mockup that was made before
    Show(Show),
    /// Print what was decided about each clip of a mockup
    Review { folder: PathBuf },
    /// Make the clips. Only those that are missing or changed are made
    Render(Render),
    /// List every take of each clip, and what changed between them
    Takes { plan: PathBuf },
    /// Make a sheet of frames for each clip, and list what is measurably wrong
    Inspect {
        plan: PathBuf,
        /// Folder for the sheets
        #[arg(long, value_name = "FOLDER")]
        out: PathBuf,
        /// Only these clips, such as c01,c04
        #[arg(long, value_delimiter = ',', value_name = "CLIPS")]
        only: Vec<String>,
    },
    /// Join the clips and their sound into a film
    Assemble {
        /// One plan, or each chapter's plan in order
        #[arg(required = true)]
        plans: Vec<PathBuf>,
        /// The film to write, such as film.mp4
        #[arg(long)]
        out: PathBuf,
    },
    /// Make a film ready to show: full size, captions, an ending and a safe sound level
    Finish(finish::Finish),
}

#[derive(Args)]
pub struct Render {
    plan: PathBuf,
    /// The reviewed mockup. Only clips approved in it are made
    #[arg(long, value_name = "FOLDER")]
    mockup: Option<PathBuf>,
    /// Make clips nobody has reviewed. Only when the user chose to skip the mockup
    #[arg(long, conflicts_with = "mockup")]
    no_mockup: bool,
    /// Only these clips, such as c01,c04
    #[arg(long, value_delimiter = ',', value_name = "CLIPS")]
    only: Vec<String>,
    /// Only say what would be made, and why
    #[arg(long)]
    dry_run: bool,
    /// Return once the requests are accepted. Run the command again to save the clips
    #[arg(long)]
    no_wait: bool,
}

#[derive(Args)]
pub struct Storyboard {
    plan: PathBuf,
    /// Folder for storyboard.md and prompts/
    #[arg(long, value_name = "FOLDER")]
    out: PathBuf,
}

#[derive(Args)]
pub struct Mockup {
    /// One plan, or each chapter's plan in order
    #[arg(required = true)]
    plans: Vec<PathBuf>,
    /// Folder for the mockup and its reviews
    #[arg(long, value_name = "FOLDER")]
    out: PathBuf,
    /// Only say what would be made
    #[arg(long)]
    dry_run: bool,
    #[command(flatten)]
    web: web::Options,
}

#[derive(Args)]
pub struct Show {
    folder: PathBuf,
    #[command(flatten)]
    web: web::Options,
}

pub fn run(command: Command) -> Result<()> {
    match command {
        Command::Fields { part } => print!("{}", schema::fields(&schema::FILM, part.as_deref())?),
        Command::Check { plan } => {
            let plan = Plan::load(&plan)?;
            print!("{}", summary(&plan));
        }
        Command::Storyboard(Storyboard { plan: file, out }) => {
            let plan = Plan::load(&file)?;
            storyboard::write(&plan, &file, &out)?;
            println!("{}", out.join("storyboard.md").display());
        }
        Command::Mockup(Mockup { plans, out, dry_run, web }) => {
            ffmpeg::need()?;
            let plans = load(plans)?;
            if dry_run {
                return mockup::missing(&plans);
            }
            mockup::build(&plans, &out)?;
            show(&out, &web)?;
        }
        Command::Show(Show { folder, web }) => show(&folder, &web)?,
        Command::Review { folder } => mockup::decided(&folder)?,
        Command::Render(Render { plan: path, mockup, no_mockup, only, dry_run, no_wait }) => {
            ffmpeg::need()?;
            render::run(&Plan::load(&path)?, &path, &render::Options { only, mockup, no_mockup, dry_run, no_wait })?;
        }
        Command::Takes { plan } => render::list(&Plan::load(&plan)?, &plan)?,
        Command::Inspect { plan, out, only } => {
            ffmpeg::need()?;
            inspect::run(&Plan::load(&plan)?, &plan, &out, &only)?;
        }
        Command::Assemble { plans, out } => {
            ffmpeg::need()?;
            assemble::run(&load(plans)?, &out)?;
        }
        Command::Finish(options) => {
            ffmpeg::need()?;
            finish::run(options)?;
        }
    }
    Ok(())
}

fn load(plans: Vec<PathBuf>) -> Result<Vec<(PathBuf, Plan)>> {
    plans.into_iter().map(|p| Plan::load(&p).map(|plan| (p, plan))).collect()
}

fn show(folder: &Path, web: &web::Options) -> Result<()> {
    let folder = real(folder)?;
    if !folder.join(mockup::FILM).is_file() {
        return Err(format!("{} holds no mockup. Make one with eon film mockup", folder.display()));
    }
    if web.serving() {
        return web.serve(mockup::Page::new(folder));
    }
    let name = text(&folder)?;
    web::show("film", web, &["film".into(), "show".into(), name.into()], Some(&json!({ "folder": name })))
}

/// What the plan holds, and its notes.
fn summary(plan: &Plan) -> String {
    let shots = plan.clips.iter().map(|c| c.shots.len()).sum();
    let lines = plan.clips.iter().map(|c| c.dialogue.len()).sum();
    let mut text = format!("The plan is valid: {:.1} s, {}, {}, {}.\n", plan.seconds(), count(plan.clips.len(), "clip"), count(shots, "shot"), count(lines, "line"));
    let notes = notes::notes(plan);
    if !notes.is_empty() {
        text += "\nFix each of these, or leave it on purpose:\n";
    }
    for n in notes {
        text += &format!("- {}: {}. {}\n", n.about, n.places.join("; "), n.advice);
    }
    text
}
