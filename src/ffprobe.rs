use crate::utils::CommandExt as _;
use anyhow::Context;
use serde::Deserialize;
use serde_aux::prelude::*;
use std::cmp::max_by_key;
use std::ops::Range;
use std::path::Path;
use std::process::{Command, Stdio};

const FLAGS: &[&str] = &[
    "-v",
    "error",
    "-of",
    "json",
    "-show_entries",
    concat!(
        "stream=index,width,height,codec_name,codec_type,avg_frame_rate,bit_rate",
        ":",
        "stream_disposition=default",
        ":",
        "format=duration",
        ":",
        "error"
    ),
];

const GENERAL_ERROR_RANGE: Range<i64> = -100..0;

#[derive(Deserialize, Debug)]
struct FFProbeOutput {
    streams: Vec<FFProbeOutputStream>,
    format: FFProbeOutputFormat,
}

#[derive(Deserialize, Debug)]
#[serde(tag = "codec_type", rename_all = "lowercase")]
enum FFProbeOutputStream {
    Video(FFProbeOutputVideoStream),
    Audio(FFProbeOutputAudioStream),
    #[serde(other)]
    Other,
}

#[derive(Deserialize, Debug)]
struct FFProbeOutputVideoStream {
    index: u32,
    #[serde(default)]
    codec_name: String,
    #[serde(default)]
    width: u32,
    #[serde(default)]
    height: u32,
    #[serde(default)]
    avg_frame_rate: String,
    #[serde(default, deserialize_with = "deserialize_option_number_from_string")]
    bit_rate: Option<u64>,
    disposition: FFProbeOutputStreamDisposition,
}

#[derive(Deserialize, Debug)]
struct FFProbeOutputAudioStream {
    index: u32,
    #[serde(default)]
    codec_name: String,
    #[serde(default, deserialize_with = "deserialize_option_number_from_string")]
    bit_rate: Option<u64>,
    disposition: FFProbeOutputStreamDisposition,
}

#[derive(Deserialize, Debug)]
struct FFProbeOutputStreamDisposition {
    #[serde(deserialize_with = "deserialize_bool_from_anything")]
    default: bool,
}

#[derive(Deserialize, Debug)]
struct FFProbeOutputFormat {
    #[serde(default, deserialize_with = "deserialize_number_from_string")]
    duration: f64,
}

#[derive(Deserialize, Debug)]
struct FFProbeErrorOutput {
    error: FFProbeError,
}

#[derive(Deserialize, Debug)]
struct FFProbeError {
    code: i64,
    string: String,
}

#[derive(Debug)]
pub(crate) struct VideoInfo {
    pub(crate) duration: f64,
    pub(crate) video: VideoInfoVideoStream,
    pub(crate) audio: Option<VideoInfoAudioStream>,
}

#[derive(Debug)]
pub(crate) struct VideoInfoVideoStream {
    pub(crate) index: u32,
    pub(crate) codec_name: String,
    pub(crate) width: u32,
    pub(crate) height: u32,
    pub(crate) avg_frame_rate: f64,
    pub(crate) bit_rate: Option<u64>,
}

#[derive(Debug)]
pub(crate) struct VideoInfoAudioStream {
    pub(crate) index: u32,
    pub(crate) codec_name: String,
    pub(crate) bit_rate: Option<u64>,
}

pub(crate) fn probe_video(input_path: &Path) -> anyhow::Result<Option<VideoInfo>> {
    let ffprobe_result = Command::new("ffprobe")
        .stdin(Stdio::null())
        .args(FLAGS)
        .arg(input_path)
        .no_console_window()
        .output()?;

    if !ffprobe_result.status.success() {
        let ffprobe_output = serde_json::from_slice::<FFProbeErrorOutput>(&ffprobe_result.stdout)
            .context("Failed to read ffprobe output")?;

        if GENERAL_ERROR_RANGE.contains(&ffprobe_output.error.code) {
            eprintln!(
                "ffprobe failed for {}: {}",
                input_path.display(),
                ffprobe_output.error.string
            );
        }

        return Ok(None);
    }

    let ffprobe_output = serde_json::from_slice::<FFProbeOutput>(&ffprobe_result.stdout)
        .context("Failed to read ffprobe output")?;

    let mut video_stream: Option<FFProbeOutputVideoStream> = None;
    let mut audio_stream: Option<FFProbeOutputAudioStream> = None;

    for stream in ffprobe_output.streams {
        match stream {
            FFProbeOutputStream::Video(stream) => {
                video_stream = max_by_key(video_stream, Some(stream), |s| {
                    s.as_ref()
                        .map(|s| (s.disposition.default, s.width * s.height))
                });
            }
            FFProbeOutputStream::Audio(stream) => {
                audio_stream = max_by_key(audio_stream, Some(stream), |s| {
                    s.as_ref().map(|s| s.disposition.default)
                });
            }
            FFProbeOutputStream::Other => {}
        }
    }

    let Some(video_stream) = video_stream else {
        return Ok(None);
    };

    let (avg_frame_rate_left_raw, avg_frame_rate_right_raw) = video_stream
        .avg_frame_rate
        .split_once('/')
        .unwrap_or(("0", "0"));

    let avg_frame_rate_left: f64 = avg_frame_rate_left_raw.parse().unwrap_or(0.0);
    let avg_frame_rate_right: f64 = avg_frame_rate_right_raw.parse().unwrap_or(0.0);
    let avg_frame_rate = avg_frame_rate_left / avg_frame_rate_right;

    if !avg_frame_rate.is_finite()
        || avg_frame_rate <= 0.0
        || video_stream.width == 0
        || video_stream.height == 0
        || ffprobe_output.format.duration <= 0.0
    {
        return Ok(None);
    }

    let video_info_video_stream = VideoInfoVideoStream {
        index: video_stream.index,
        codec_name: video_stream.codec_name,
        width: video_stream.width,
        height: video_stream.height,
        avg_frame_rate,
        bit_rate: video_stream.bit_rate,
    };

    let video_info_audio_stream = audio_stream.map(|audio_stream| VideoInfoAudioStream {
        index: audio_stream.index,
        codec_name: audio_stream.codec_name,
        bit_rate: audio_stream.bit_rate,
    });

    Ok(Some(VideoInfo {
        duration: ffprobe_output.format.duration,
        audio: video_info_audio_stream,
        video: video_info_video_stream,
    }))
}
