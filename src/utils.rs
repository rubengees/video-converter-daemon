use directories::UserDirs;
use std::path::{Path, PathBuf};
use url::Url;

const APP_DIR_NAME: &str = "video-converter-daemon";

pub(crate) fn default_input_dir() -> PathBuf {
    default_base_dir().join("input")
}

pub(crate) fn default_output_dir() -> PathBuf {
    default_base_dir().join("output")
}

fn default_base_dir() -> PathBuf {
    videos_dir().join(APP_DIR_NAME)
}

fn videos_dir() -> PathBuf {
    UserDirs::new().map_or_else(
        || PathBuf::from("Videos"),
        |user_dirs| {
            user_dirs
                .video_dir()
                .map_or_else(|| user_dirs.home_dir().join("Videos"), Path::to_path_buf)
        },
    )
}

pub(crate) fn file_url(path: &Path) -> String {
    Url::from_file_path(path).map_or_else(|()| path.display().to_string(), |url| url.to_string())
}
