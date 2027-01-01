mod ffmpeg;
mod ffmpeg_flags;
mod ffprobe;
mod lock;
mod utils;

use crate::ffmpeg::convert_video;
use crate::ffprobe::probe_video;
use crate::utils::{CommandExt as _, default_input_dir, default_output_dir, file_url};
use anyhow::{Context, ensure};
use clap::Parser;
use itertools::Itertools;
use mpsc::channel;
use notify_debouncer_full::notify::RecursiveMode;
use notify_debouncer_full::{DebounceEventResult, new_debouncer};
use std::fs::create_dir_all;
use std::path::PathBuf;
use std::process::Command;
use std::time::Duration;
use std::{path, path::Path, sync::mpsc};
use walkdir::WalkDir;

#[derive(Parser)]
#[command(version, about, long_about = None)]
struct Cli {
    #[arg(
        short,
        long,
        value_name = "INPUT",
        env = "VIDEO_CONVERTER_DAEMON_INPUT",
        help = "Input folder"
    )]
    input: Option<PathBuf>,

    #[arg(
        short,
        long,
        value_name = "OUTPUT",
        env = "VIDEO_CONVERTER_DAEMON_OUTPUT",
        help = "Output folder"
    )]
    output: Option<PathBuf>,
}

fn main() -> anyhow::Result<()> {
    let cli = Cli::parse();

    let input = path::absolute(cli.input.unwrap_or_else(default_input_dir))
        .context("Invalid input path")?;
    let output = path::absolute(cli.output.unwrap_or_else(default_output_dir))
        .context("Invalid output path")?;

    ensure_ffmpeg_and_ffprobe()?;

    println!("Starting video-converter-daemon");

    let mut instance_lock = lock::SingleInstanceLock::acquire()?;
    let Some(_instance_guard) = instance_lock.try_lock()? else {
        eprintln!("Another instance of video-converter-daemon is already running");

        return Ok(());
    };

    create_dir_all(&input)
        .with_context(|| format!("Failed to create input directory {}", input.display()))?;
    create_dir_all(&output)
        .with_context(|| format!("Failed to create output directory {}", output.display()))?;

    println!("  Input:  {}", file_url(&input));
    println!("  Output: {}", file_url(&output));

    println!("Starting file watcher");

    let (tx, rx) = channel::<DebounceEventResult>();
    let mut watcher =
        new_debouncer(Duration::from_secs(1), None, tx).context("Failed to create watcher")?;

    watcher
        .watch(&input, RecursiveMode::Recursive)
        .with_context(|| format!("Failed to start watcher in {}", input.display()))?;

    println!("Checking input folder");

    try_convert_path(&input, &input, &output);

    println!("Waiting for file events");

    for event in rx {
        match event {
            Ok(events) => {
                for event in events {
                    if !(event.kind.is_create() || event.kind.is_modify()) {
                        continue;
                    }

                    // Renames report both the old and new paths; the old one no
                    // longer exists, so `try_convert` skips it on its own.
                    for path in &event.paths {
                        try_convert_path(&input, path, &output);
                    }
                }
            }
            Err(e) => eprintln!("Directory watch errors: {}", e.iter().join(", ")),
        }
    }

    Ok(())
}

fn ensure_ffmpeg_and_ffprobe() -> anyhow::Result<()> {
    for tool in ["ffmpeg", "ffprobe"] {
        let output = Command::new(tool)
            .arg("-version")
            .no_console_window()
            .output()
            .with_context(|| format!("{tool} is required but not found on PATH"))?;

        ensure!(
            output.status.success(),
            "{tool} is required but failed to start"
        );
    }

    Ok(())
}

fn try_convert_path(input_dir: &Path, path: &Path, output_dir: &Path) {
    for entry in WalkDir::new(path) {
        match entry {
            Ok(entry) => {
                let Ok(relative_path) = entry.path().strip_prefix(input_dir) else {
                    continue;
                };

                if let Err(e) = try_convert(input_dir, relative_path, output_dir) {
                    eprintln!("Failed to convert file {}: {e:#}", entry.path().display());
                }
            }
            Err(e) => eprintln!("Directory list error: {e:#}"),
        }
    }
}

fn try_convert(input_dir: &Path, input_file: &Path, output_dir: &Path) -> anyhow::Result<()> {
    let full_path = &input_dir.join(input_file);

    if !full_path.is_file() {
        return Ok(());
    }

    let mut output_path = output_dir.join(input_file);
    output_path.set_extension("mp4");

    if output_path.exists() {
        println!("{} already exists", file_url(&output_path));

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

    convert_video(full_path, &output_path, &video_info)?;

    println!(
        "Successfully converted {} -> {}",
        file_url(full_path),
        file_url(&output_path)
    );

    Ok(())
}
