mod ffmpeg;
mod ffprobe;

use crate::ffmpeg::convert_video;
use crate::ffprobe::probe_video;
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
    // TODO: Test
    // for entry in fs::read_dir("output")? {
    //     fs::remove_file(entry?.path())?;
    // }

    let cli = Cli::parse();
    let input = std::path::absolute(cli.input).context("Invalid input path")?;
    let output = std::path::absolute(cli.output).context("Invalid output path")?;

    println!("Starting video-converter-daemon");
    println!("  Input: file://{}", input.as_path().display());
    println!("  Output: file://{}", output.as_path().display());

    create_dir_all(&input)
        .with_context(|| format!("Failed to create input directory {}", input.display()))?;
    create_dir_all(&output)
        .with_context(|| format!("Failed to create output directory {}", output.display()))?;

    println!("Starting file watcher");

    let (tx, rx) = mpsc::channel::<notify::Result<Event>>();
    let mut watcher = notify::recommended_watcher(tx).context("Failed to create watcher")?;

    watcher
        .watch(Path::new(&input), RecursiveMode::Recursive)
        .with_context(|| format!("Failed to start watcher in {}", input.display()))?;

    println!("Checking input folder");

    let dir = fs::read_dir(&input)
        .with_context(|| format!("Failed to read input directory {}", input.display()))?;

    for entry in dir {
        match entry {
            Ok(entry) => try_convert(&entry.path())?,
            Err(e) => eprintln!("Directory list error: {e}"),
        }
    }

    // TODO: Test
    // try_convert(&PathBuf::from_str("input/example-streams.mkv").unwrap())?;

    println!("Waiting for file events");

    for event in rx {
        match event {
            Ok(event) => {
                if !(event.kind.is_create() || event.kind.is_modify()) {
                    continue;
                }

                for path in event.paths {
                    try_convert(&path.to_path_buf())?
                }
            }
            Err(e) => eprintln!("Directory watch error: {e}"),
        }
    }

    Ok(())
}

fn try_convert(input_path: &Path) -> anyhow::Result<()> {
    if input_path.is_dir() {
        return Ok(());
    }

    let file_name = match input_path.file_name() {
        Some(name) => name,
        None => return Ok(()),
    };

    let output_path = &Path::new("output").join(file_name);

    if fs::exists(output_path).unwrap_or(false) {
        println!("File {} already exists", output_path.display());

        return Ok(());
    }

    let Some(video_info) = probe_video(input_path)? else {
        return Ok(());
    };

    create_dir_all("output").context("Failed to create output directory")?;

    match convert_video(input_path, output_path, video_info) {
        Ok(_) => println!("Successfully converted file {}", input_path.display()),
        Err(err) => eprintln!("Failed to convert file {}: {err}", input_path.display()),
    }

    Ok(())
}
