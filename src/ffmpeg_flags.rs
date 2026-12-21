use crate::ffprobe::VideoInfo;

pub const BASE_FLAGS: &[&str] = &["-y", "-progress", "pipe:1", "-loglevel", "error"];

pub fn ffmpeg_platform_flags() -> Vec<String> {
    let mut flags: Vec<String> = Vec::new();

    if cfg!(windows) {
        flags.extend(
            ["-hwaccel", "d3d11va", "-hwaccel_output_format", "d3d11"]
                .iter()
                .map(|&s| s.to_string()),
        )
    } else {
        flags.extend(
            [
                "-hwaccel",
                "vaapi",
                "-hwaccel_device",
                "/dev/dri/renderD128",
                "-hwaccel_output_format",
                "vaapi",
            ]
            .iter()
            .map(|&s| s.to_string()),
        )
    }

    flags
}

pub fn ffmpeg_input_flags(video_info: &VideoInfo) -> Vec<String> {
    let mut flags: Vec<String> = vec!["-f".to_string(), "mp4".to_string()];

    flags.extend(["-map".to_string(), format!("0:{}", video_info.video.index)]);

    if let Some(audio) = &video_info.audio {
        flags.extend(["-map".to_string(), format!("0:{}", audio.index)]);
    }

    flags
}

const AV1_BPP: f64 = 0.1;
const FRAME_EXPONENT: f64 = 0.75;
const FRAME_RATES: &[u16] = &[30, 60, 120, 144, 240];

pub fn ffmpeg_output_flags(video_info: &VideoInfo) -> Vec<String> {
    let mut flags: Vec<String> = Vec::new();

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

    let video_bit_rate = video_info.video.bit_rate;
    let video_already_converted = video_info.video.codec_name == "av1"
        && video_bit_rate.is_some_and(|bit_rate| bit_rate <= target_bitrate as u64);

    let video_arg_fps = target_frame_rate.to_string();
    let video_arg_bitrate = target_bitrate.to_string();
    let video_arg_maxrate = (target_bitrate * 1.25).round().to_string();

    if video_already_converted {
        flags.extend(["-c:v".to_string(), "copy".to_string()]);
    } else {
        let encoder = if cfg!(windows) {
            "av1_amf"
        } else {
            "av1_vaapi"
        };

        flags.extend([
            "-c:v".to_string(),
            encoder.to_string(),
            "-fpsmax".to_string(),
            video_arg_fps,
            "-b:v".to_string(),
            video_arg_bitrate,
            "-maxrate".to_string(),
            video_arg_maxrate,
        ]);
    }

    if let Some(audio) = &video_info.audio {
        if audio.codec_name == "opus" && audio.bit_rate.is_some_and(|bit_rate| bit_rate <= 128_000)
        {
            flags.extend(["-c:a".to_string(), "copy".to_string()]);
        } else {
            flags.extend(
                ["-c:a", "libopus", "-b:a", "128k"]
                    .iter()
                    .map(|flag| flag.to_string()),
            );
        }
    }

    flags
}
