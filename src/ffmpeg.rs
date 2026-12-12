use crate::ffprobe::VideoInfo;
use anyhow::Context;
use itertools::Itertools;
use std::fs;
use std::io::{BufRead, BufReader};
use std::path::Path;
use std::process::{Command, Stdio};
use std::str::FromStr;

const AV1_BPP: f64 = 0.1;
const FRAME_EXPONENT: f64 = 0.75;
const FRAME_RATES: &[u16] = &[30, 60, 120, 144, 240];

const BASE_FLAGS: &[&str] = &[
    "-y",
    "-progress",
    "pipe:1",
    "-loglevel",
    "error",
    "-f",
    "mp4",
];

const LINUX_FLAGS: &[&str] = &[
    "-hwaccel",
    "vaapi",
    "-hwaccel_device",
    "/dev/dri/renderD128",
    "-hwaccel_output_format",
    "vaapi",
];

const WINDOWS_FLAGS: &[&str] = &["-hwaccel", "d3d11va", "-hwaccel_output_format", "d3d11"];

const LINUX_AMD_ENCODER: &str = "av1_vaapi";
const WINDOWS_AMD_ENCODER: &str = "av1_amf";

const BASE_OUTPUT_AUDIO_FLAGS: &[&str] = &["-c:a", "libopus", "-b:a", "128k"];

pub fn convert_video(
    input_path: &Path,
    output_path: &Path,
    video_info: VideoInfo,
) -> anyhow::Result<()> {
    let target_frame_rate = FRAME_RATES
        .iter()
        .min_by_key(|&&x| x.abs_diff(video_info.video.avg_frame_rate.round() as u16))
        .unwrap_or(&60);

    let target_bitrate = f64::round(
        f64::from(video_info.video.width)
            * f64::from(video_info.video.height)
            * f64::powf(f64::from(*target_frame_rate), FRAME_EXPONENT)
            * AV1_BPP,
    );

    let mut ffmpeg_command = Command::new("ffmpeg");

    let mut stream_indices = vec!["-map".to_string(), format!("0:{}", video_info.video.index)];

    if let Some(audio) = &video_info.audio {
        stream_indices.push("-map".to_string());
        stream_indices.push(format!("0:{}", audio.index));
    }

    let platform_flags = if cfg!(windows) {
        WINDOWS_FLAGS
    } else {
        LINUX_FLAGS
    };

    let video_already_converted = video_info.video.codec_name == "av1"
        && (1..=target_bitrate as u64).contains(&video_info.video.bit_rate.unwrap_or_default());

    let fps = target_frame_rate.to_string();
    let bitrate = target_bitrate.to_string();
    let maxrate = (target_bitrate * 1.25).round().to_string();

    let video_args = if video_already_converted {
        vec!["-c:v", "copy"]
    } else {
        let encoder = if cfg!(windows) {
            WINDOWS_AMD_ENCODER
        } else {
            LINUX_AMD_ENCODER
        };

        vec![
            "-c:v",
            encoder,
            "-fpsmax",
            fps.as_str(),
            "-b:v",
            bitrate.as_str(),
            "-maxrate",
            maxrate.as_str(),
        ]
    };

    let audio_args = match &video_info.audio {
        Some(audio) => {
            if audio.codec_name == "opus"
                && (1..=128_000).contains(&audio.bit_rate.unwrap_or_default())
            {
                vec!["-c:a", "copy"]
            } else {
                BASE_OUTPUT_AUDIO_FLAGS.iter().copied().collect_vec()
            }
        }
        None => vec![],
    };

    let tmp_output_path = &output_path.with_added_extension("part");

    ffmpeg_command
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .args(BASE_FLAGS)
        .args(platform_flags)
        .arg("-i")
        .arg(input_path)
        .args(stream_indices)
        .args(["-f", "mp4"])
        .args(video_args)
        .args(audio_args)
        .arg(tmp_output_path);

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
            if left == "out_time_us" {
                out_time_us = f64::from_str(right).unwrap_or_default();
            } else if left == "fps" {
                fps = f64::from_str(right).unwrap_or_default();
            } else if left == "progress" {
                let progress_percent = f64::min(100.0, (out_time_us / duration_us) * 100.0);

                println!("{progress_percent:.1}% ({fps} fps)",)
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
        let stderr = String::from_utf8(result.stderr).unwrap_or_default();
        let stderr = stderr.trim();

        eprintln!(
            "Failed to convert file {}{}",
            input_path.to_string_lossy(),
            if !stderr.is_empty() { ":" } else { "" }
        );

        if !stderr.is_empty() {
            eprintln!("{}", indent::indent_all_by(2, stderr))
        }
    }

    Ok(())
}
