$ErrorActionPreference = 'Stop'
$downloadUrl = 'https://ffmpeg.org/download.html'

# Deferred custom actions run from the installer service; restore user paths.
$env:USERPROFILE = [Environment]::GetFolderPath('UserProfile')
$env:LOCALAPPDATA = [Environment]::GetFolderPath('LocalApplicationData')
$env:APPDATA = [Environment]::GetFolderPath('ApplicationData')
$env:TEMP = Join-Path $env:LOCALAPPDATA 'Temp'
$env:TMP = $env:TEMP

function Update-Path {
    $env:Path = @(
        [Environment]::GetEnvironmentVariable('Path', 'Machine'),
        [Environment]::GetEnvironmentVariable('Path', 'User')
    ) -join ';'

    $wingetLinks = Join-Path $env:LOCALAPPDATA 'Microsoft\WinGet\Links'
    if (Test-Path -LiteralPath $wingetLinks) {
        $env:Path += ";$wingetLinks"
    }
}

function Has-FFmpeg {
    return (Get-Command ffmpeg -ErrorAction SilentlyContinue) -and (Get-Command ffprobe -ErrorAction SilentlyContinue)
}

try {
    Update-Path

    if (-not (Has-FFmpeg)) {
        $winget = Get-Command winget -ErrorAction SilentlyContinue | Select-Object -First 1 -ExpandProperty Source

        if (-not $winget) {
            $winget = Join-Path $env:LOCALAPPDATA 'Microsoft\WindowsApps\winget.exe'

            if (-not (Test-Path -LiteralPath $winget)) {
                throw (
                    "ffmpeg is not installed and winget is unavailable. " +
                    "Install ffmpeg from $downloadUrl and run setup again."
                )
            }
        }

        $wingetArgs = @(
            'install',
            '--id', 'Gyan.FFmpeg.Essentials',
            '--exact',
            '--source', 'winget',
            '--accept-package-agreements',
            '--accept-source-agreements',
            '--disable-interactivity',
            '--silent'
        )
        & $winget @wingetArgs
        $exitCode = $LASTEXITCODE

        Update-Path
        if (-not (Has-FFmpeg)) {
            throw (
                "Failed to install ffmpeg with winget (exit code $exitCode). " +
                "Install ffmpeg from $downloadUrl and run setup again."
            )
        }
    }
} catch {
    Write-Error $_.Exception.Message -ErrorAction Continue
    exit 1
}
