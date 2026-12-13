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
use std::{fs, path::Path, sync::mpsc};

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
    let input = std::path::absolute(cli.input).context("Invalid input path")?;
    let output = std::path::absolute(cli.output).context("Invalid output path")?;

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

    let dir = fs::read_dir(&input)
        .with_context(|| format!("Failed to read input directory {}", input.display()))?;

    for entry in dir {
        match entry {
            Ok(entry) => {
                if let Err(e) = try_convert(&entry.path(), &output) {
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
                    if let Err(e) = try_convert(&path, &output) {
                        eprintln!("Failed to convert file {}: {e:#}", path.display())
                    }
                }
            }
            Err(e) => eprintln!("Directory watch error: {e:#}"),
        }
    }

    Ok(())
}

fn try_convert(input_path: &Path, output_dir: &Path) -> anyhow::Result<()> {
    if input_path.is_dir() {
        return Ok(());
    }

    let file_name = match input_path.file_name() {
        Some(name) => name,
        None => return Ok(()),
    };

    let output_path = &output_dir.join(file_name);

    if fs::exists(output_path).unwrap_or(false) {
        println!("{} already exists", file_url(output_path));

        return Ok(());
    }

    let Some(video_info) = probe_video(input_path)? else {
        return Ok(());
    };

    create_dir_all(output_dir)
        .with_context(|| format!("Failed to create output directory {}", output_dir.display()))?;

    convert_video(input_path, output_path, video_info)?;

    println!(
        "Successfully converted {} -> {}",
        file_url(input_path),
        file_url(output_path)
    );

    Ok(())
}
