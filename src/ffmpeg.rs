use crate::ffmpeg_flags::{
    BASE_FLAGS, ffmpeg_input_flags, ffmpeg_output_flags, ffmpeg_platform_flags,
};
use crate::ffprobe::VideoInfo;
use crate::utils::CommandExt as _;
use anyhow::{Context, anyhow};
use itertools::Itertools;
use std::fs;
use std::io::{BufRead, BufReader};
use std::path::Path;
use std::process::{Command, Stdio};

pub fn convert_video(
    input_path: &Path,
    output_path: &Path,
    video_info: &VideoInfo,
) -> anyhow::Result<()> {
    let mut ffmpeg_command = Command::new("ffmpeg");

    let platform_flags = ffmpeg_platform_flags();
    let input_flags = ffmpeg_input_flags(video_info);
    let output_flags = ffmpeg_output_flags(video_info);

    let tmp_output_path = &output_path.with_added_extension("part");

    ffmpeg_command
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .args(BASE_FLAGS)
        .args(platform_flags)
        .arg("-i")
        .arg(input_path)
        .args(input_flags)
        .args(output_flags)
        .arg(tmp_output_path)
        .no_console_window();

    println!(
        "Starting conversion: {}",
        std::iter::once(ffmpeg_command.get_program())
            .chain(ffmpeg_command.get_args())
            .map(|s| s.to_string_lossy())
            .join(" ")
    );

    let mut child = ffmpeg_command.spawn()?;

    let duration_us = video_info.duration * 1_000_000.0;
    let mut out_time_us = 0.0;
    let mut fps = 0f64;

    for line in BufReader::new(child.stdout.take().context("Failed to call ffmpeg")?).lines() {
        let line = line.context("Failed to read ffmpeg output")?;

        if let Some((left, right)) = line.split_once('=') {
            match left {
                "out_time_us" => out_time_us = right.parse().unwrap_or_default(),
                "fps" => fps = right.parse().unwrap_or_default(),
                "progress" => {
                    let progress_percent = f64::min(100.0, (out_time_us / duration_us) * 100.0);

                    println!("{progress_percent:.1}% ({fps} fps)");
                }
                _ => {}
            }
        }
    }

    let result = child
        .wait_with_output()
        .context("Failed to wait for ffmpeg process")?;

    if result.status.success() {
        fs::rename(tmp_output_path, output_path).with_context(|| {
            format!(
                "Failed to move {} to {}",
                tmp_output_path.display(),
                output_path.display()
            )
        })?;
    } else {
        let _ = fs::remove_file(tmp_output_path);

        let stderr = String::from_utf8(result.stderr).unwrap_or_default();
        let stderr = stderr.trim();

        return if stderr.is_empty() {
            Err(anyhow!("ffmpeg error"))
        } else {
            Err(anyhow!("ffmpeg error: {stderr}"))
        };
    }

    Ok(())
}
