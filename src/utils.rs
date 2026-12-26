use directories::{ProjectDirs, UserDirs};
use std::path::{Path, PathBuf};
use std::process::Command;
use url::Url;

const APP_DIR_NAME: &str = "video-converter-daemon";

pub(crate) fn default_input_dir() -> PathBuf {
    default_base_dir().join("input")
}

pub(crate) fn default_output_dir() -> PathBuf {
    default_base_dir().join("output")
}

pub(crate) fn data_dir() -> PathBuf {
    ProjectDirs::from("", "", APP_DIR_NAME)
        .map_or_else(default_base_dir, |dirs| dirs.data_dir().to_path_buf())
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

pub(crate) trait CommandExt {
    fn no_console_window(&mut self) -> &mut Self;
}

#[cfg(windows)]
impl CommandExt for Command {
    fn no_console_window(&mut self) -> &mut Self {
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;

        std::os::windows::process::CommandExt::creation_flags(self, CREATE_NO_WINDOW)
    }
}

#[cfg(not(windows))]
impl CommandExt for Command {
    fn no_console_window(&mut self) -> &mut Self {
        self
    }
}
