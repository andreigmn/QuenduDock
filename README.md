<img src="assets/badge128.png" alt="QuenduDock mascot" width="88">

# QuenduDock

## [⬇ Download for Windows (64-bit)](https://github.com/andreigmn/QuenduDock/releases/latest/download/QuenduDock-Windows-x64.zip)

Extract the ZIP and open **ClipDock.exe**. [Release notes](https://github.com/andreigmn/QuenduDock/releases/latest)

A small native Windows app for saving YouTube videos and Shorts as MP4 files. Choose a resolution, set optional trim times, and save the result on your PC.

**Windows 10 or 11 x64** · **Rust and Win32** · **MIT license**

## Using QuenduDock

1. Open **ClipDock.exe**. The window title is QuenduDock.
2. Paste a video or Shorts link. The app contacts YouTube to load the available resolutions.
3. Choose a quality. Keep the default times for the full video or set a range. For example, enter `0:05` and `0:20` to save a 15-second clip.
4. Choose **Download MP4**. Use **Open folder** to find it in your Videos folder under QuenduDock, or select **Change** to choose another folder.

Use only media you have permission to download. The app handles one finished video at a time. Live streams and videos requiring sign-in may be unavailable.

## First use and privacy

Pasting a link starts a network request. Processing takes place on your computer. The app downloads the full selected video before trimming, so leave space for the original and the finished clip.

On the first link, QuenduDock uses Windows curl and tar to download and extract missing helpers under `%LOCALAPPDATA%\QuenduDock\tools-v1`. Allow roughly 200 MB of network traffic and 500 MB of free space for setup. It checks SHA-256 hashes for new downloads and can reuse existing ClipDock, Node.js and WinGet FFmpeg installations. Removing the app and its tools-v1 directory leaves saved videos in place.

## Building from source

Use a Windows x64 machine with stable Rust, Cargo, a compatible Windows linker and PowerShell 7. The release build was tested with Rust 1.101.0 on the x86_64-pc-windows-gnu toolchain.

```powershell
cargo test --locked
pwsh -File ./build.ps1
```

The build produces an unsigned `ClipDock.exe` in the project root. The build script embeds the icon and Windows manifest with `theme.ps1`. The PNG assets are checked in, so you only need `badge.ps1` if you want to redraw them.

## Project files

- `src/main.rs` contains the window, link validation, helper setup, download and trim logic, and unit tests.
- `Cargo.lock` pins the Rust dependencies.
- `assets/` contains the mascot at each Windows icon size.

## License and dependencies

The original QuenduDock code and artwork are released under the [MIT license](LICENSE). Third-party software retains its own licenses. The external tools are downloaded separately from [yt-dlp](https://github.com/yt-dlp/yt-dlp/releases/tag/2026.12.12), [Node.js](https://nodejs.org/dist/v26.14.0/) and [Gyan's FFmpeg builds](https://github.com/GyanD/codexffmpeg/releases/tag/9.1).
