# video-converter-daemon

> [!WARNING]
> This project is still under development and may change or break.

Watches a folder and automatically converts new videos to AV1 using `ffmpeg`.

## Installation

Prebuilt packages (`.deb`, `.rpm`, `.msi`) are available on the [releases page](https://github.com/rubengees/video-converter-daemon/releases). On Arch Linux, install `video-converter-daemon-bin` from the AUR. Alternatively, build from source with `cargo build --release`.

On Linux, the intended setup is running it as a `systemd` user service. After installing a package, enable and start it:

```sh
systemctl --user enable --now video-converter-daemon.service
```

On Windows, the MSI installs the app per-user and adds it to auto-start on login. It checks for `ffmpeg`/`ffprobe` and installs them via `winget` (`Gyan.FFmpeg.Essentials`) if missing, so internet access is required when they are not already installed.

The Windows installer can be built on Windows with the .NET SDK:

```powershell
cargo build --release --locked
dotnet build packaging/windows/video-converter-daemon.wixproj -c Release
```

## Running manually

Requires `ffmpeg` and `ffprobe` on your `PATH`.

```sh
video-converter-daemon [--input <INPUT>] [--output <OUTPUT>]
```

Both options are optional and can be set via `VIDEO_CONVERTER_DAEMON_INPUT` and `VIDEO_CONVERTER_DAEMON_OUTPUT` instead. By default, `<videos>/video-converter-daemon/input` and `<videos>/video-converter-daemon/output` are used, where `<videos>` is your XDG videos directory (usually `~/Videos`).
