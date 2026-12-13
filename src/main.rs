mod ffmpeg;
mod ffprobe;
mod utils;

use crate::ffmpeg::convert_video;
use crate::ffprobe::probe_video;
use crate::utils::file_url;
use anyhow::Context;
use clap::Parser;
use notify::{Event, RecursiveMode, Watcher};
use std::fs::create_dir_all;
use std::path::PathBuf;
use std::{fs, path, path::Path, sync::mpsc};
use walkdir::WalkDir;

#[derive(Parser)]
#[command(version, about, long_about = None)]
struct Cli {
    #[arg(short, long, value_name = "INPUT", default_value = "input")]
    input: PathBuf,

    #[arg(short, long, value_name = "OUTPUT", default_value = "output")]
    output: PathBuf,
}

fn main() -> anyhow::Result<()> {
    let cli = Cli::parse();
    let input = path::absolute(cli.input).context("Invalid input path")?;
    let output = path::absolute(cli.output).context("Invalid output path")?;

    println!("Starting video-converter-daemon");

    create_dir_all(&input)
        .with_context(|| format!("Failed to create input directory {}", input.display()))?;
    create_dir_all(&output)
        .with_context(|| format!("Failed to create output directory {}", output.display()))?;

    println!("  Input:  {}", file_url(&input));
    println!("  Output: {}", file_url(&output));

    println!("Starting file watcher");

    let (tx, rx) = mpsc::channel::<notify::Result<Event>>();
    let mut watcher = notify::recommended_watcher(tx).context("Failed to create watcher")?;

    watcher
        .watch(&input, RecursiveMode::Recursive)
        .with_context(|| format!("Failed to start watcher in {}", input.display()))?;

    println!("Checking input folder");

    for entry in WalkDir::new(&input) {
        match entry {
            Ok(entry) => {
                if let Err(e) = try_convert(&input, entry.relative_path(), &output) {
                    eprintln!("Failed to convert file {}: {e:#}", entry.path().display())
                }
            }
            Err(e) => eprintln!("Directory list error: {e:#}"),
        }
    }

    println!("Waiting for file events");

    for event in rx {
        match event {
            Ok(event) => {
                if !(event.kind.is_create() || event.kind.is_modify()) {
                    continue;
                }

                for path in event.paths {
                    let relative_path = path.strip_prefix(&input)?;

                    if let Err(e) = try_convert(&input, relative_path, &output) {
                        eprintln!("Failed to convert file {}: {e:#}", path.display())
                    }
                }
            }
            Err(e) => eprintln!("Directory watch error: {e:#}"),
        }
    }

    Ok(())
}

fn try_convert(input_dir: &Path, input_file: &Path, output_dir: &Path) -> anyhow::Result<()> {
    let full_path = &input_dir.join(input_file);

    if full_path.is_dir() {
        return Ok(());
    }

    let output_path = &output_dir.join(input_file);

    if fs::exists(output_path).unwrap_or(false) {
        println!("{} already exists", file_url(output_path));

        return Ok(());
    }

    let Some(video_info) = probe_video(full_path)? else {
        return Ok(());
    };

    if let Some(parent) = output_path.parent() {
        create_dir_all(parent).with_context(|| {
            format!("Failed to create output directory {}", output_dir.display())
        })?;
    }

    convert_video(full_path, output_path, video_info)?;

    println!(
        "Successfully converted {} -> {}",
        file_url(full_path),
        file_url(output_path)
    );

    Ok(())
}
