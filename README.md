<img src="assets/badge128.png" alt="QuenduDock mascot" width="88">

# QuenduDock

## [Download for Windows (64-bit)](https://github.com/andreigmn/QuenduDock/releases/latest/download/QuenduDock.exe)

Run **QuenduDock.exe** or extract the [ZIP](https://github.com/andreigmn/QuenduDock/releases/latest/download/QuenduDock-Windows-x64.zip). The interface uses the [Microsoft Edge WebView2 Runtime](https://developer.microsoft.com/microsoft-edge/webview2/), which is already installed on most Windows PCs. [Release notes](https://github.com/andreigmn/QuenduDock/releases/latest)

Save YouTube videos, Shorts and public TikTok videos as MP4, silent MP4 or MP3 files. Choose a resolution, set optional trim times, and save the result on your PC.

**Windows 10 or 11 x64** · **Rust and Win32** · **MIT license**

## Local compression and appearance

Choose **Compression** and select a video from this PC. Enter a maximum of 1–2,000 MB (decimal), use a preset or drag the slider. Choose the output folder and press **Compress MP4**. Select **Eco** to reduce CPU and memory use, **Balanced** (default) for everyday use or **Performance** to prioritize speed. QuenduDock uses single-pass H.264 with size checks and retries and keeps the first audio track as AAC when present. It may reduce resolution to meet the limit. The original stays untouched. Already-small files are skipped. FFmpeg may need to download on first use.

The appearance menu in the top right follows Windows by default. Choose **Light** or **Dark** for a remembered override, or **System** to follow Windows again.

[Join our Discord server](https://discord.gg/jqWfQ6aTCs)

## Roadmap

QuenduDock is currently available for Windows. These features are planned, with no release dates yet.

- [ ] macOS and Linux versions
- [ ] Download TikTok photo slideshows
- [ ] Download media from X posts

## Using QuenduDock

1. Open **QuenduDock.exe**.
2. Paste a YouTube, Shorts or TikTok video link. The app checks available resolutions and requests the thumbnail. **Play preview** loads a temporary full-length copy at a lower quality when available. **Play selection** starts at your trim point. Saving downloads the selected quality separately.
3. Choose a quality. Keep the default times for the full video or set a range. For example, enter `0:05` and `0:20` to save a 15-second clip.
4. Choose **MP4**, **MP4 · No sound** or **MP3 · Audio only** under Export and click the save button. Use **Open folder** to find it in your Videos folder under QuenduDock, or select **Change** to choose another folder.

**Batch** accepts up to 100 links, one per line. It skips exact duplicates and saves full videos at the best available quality or exports MP3 at 192 kbps. After partial failures, reopen Batch to retry the remaining links.

**History** lists the last 100 media downloads. File paths are stored locally in `%LOCALAPPDATA%\QuenduDock\history.json`. Clear history removes the list and keeps your media.

Use only media you have permission to download. The app handles one finished video at a time. Live streams and videos requiring sign-in may be unavailable.

### Channel transcripts

Paste a YouTube channel link such as `https://www.youtube.com/@YouTube` and choose **Download transcripts**. A link to a channel tab also scans the whole channel, including Shorts and archived streams. Select **Change** before starting to choose the parent folder.

QuenduDock saves a UTF-8 text file per captioned video in a **Transcripts - …** subfolder. Each file includes the title, link and caption text. It first checks for original English automatic captions, then checks other available captions for unmatched videos. Two workers process small batches with no fixed delay between videos. **Open folder** opens the channel folder directly. It downloads no video or audio for this task and cannot transcribe videos without captions.

Choose **Cancel** to stop. Use the same channel link and folder again to skip completed files. Keep the video ID in brackets at the end of each filename. Check **report.log** for missing captions or errors. Download speed depends on YouTube and the network. If YouTube limits requests, wait before resuming.

## Automatic updates

Starting with **v2.2.0**, QuenduDock checks this repository's latest GitHub release when you open the app and every six hours while it stays open. It never needs a startup task or an administrator account. Turn off **Automatic updates** under Settings to disable future checks and installation. This setting is saved in your Windows profile.

If a newer release is available, the app verifies an ECDSA P-256 signature on the version and SHA-256 digest, downloads the executable, and checks its digest. Starting with v2.6.0, a verified update prompts you when the app is idle. Choose **Update & restart** to install immediately or **Later** to install on normal exit. You can reopen the prompt from Settings. Earlier versions install on normal exit. Keep the app in a writable folder. The previous executable stays beside it with a versioned `.previous` extension. Early exits and offline checks retry on a later launch. This updates QuenduDock itself, not the external tools. Users of v2.0.0 and v2.1.0 need to download the latest ZIP once, extract it, and open **QuenduDock.exe**.

## First use and privacy

Pasting a video link starts a network request. Channel scans start when you choose Download transcripts. Processing takes place on your computer. The app downloads the full selected video before trimming, so leave space for the original and the finished clip.

On the first link, QuenduDock uses Windows curl and tar to download and extract missing helpers under `%LOCALAPPDATA%\QuenduDock\tools-v1`. Allow roughly 200 MB of network traffic and 500 MB of free space for setup. It checks SHA-256 hashes for new downloads and can reuse existing Node.js and WinGet FFmpeg installations. Removing the app and its tools-v1 directory leaves saved videos in place.

## Building from source

Use Windows x64 with stable Rust, Cargo, the x86_64-pc-windows-msvc target, Microsoft C++ build tools, the Windows SDK and PowerShell 7.

```powershell
cargo test --locked --target x86_64-pc-windows-msvc
pwsh -File ./build.ps1
```

The build produces an unsigned `QuenduDock.exe` in the project root. The build script embeds the icon and Windows manifest with `theme.ps1`. The PNG assets are checked in, so you only need `badge.ps1` if you want to redraw them.

## Project files

- `src/main.rs` contains the window, link validation, helper setup, download and trim logic, and unit tests.
- `src/desktop.rs` hosts WebView2 and handles playback, TikTok links and UI events.
- `src/index.html` contains the embedded interface and artwork.
- `Cargo.lock` pins the Rust dependencies.
- `assets/` contains the mascot at each Windows icon size.

## License and dependencies

The original QuenduDock code and artwork are released under the [MIT license](LICENSE). Third-party software retains its own licenses. The external tools are downloaded separately from [yt-dlp](https://github.com/yt-dlp/yt-dlp/releases/tag/2026.12.12), [Node.js](https://nodejs.org/dist/v26.14.0/) and [Gyan's FFmpeg builds](https://github.com/GyanD/codexffmpeg/releases/tag/9.1).

## Publishing an update

Bump the version in Cargo.toml, Cargo.lock and theme.ps1. Run the tests and build, then use `pwsh -File ./sign-release.ps1` on the release maintainer's Windows account. Run `cargo test --locked signed_release -- --ignored` to validate the signature. Publish the exact signed build as **QuenduDock.exe**, **QuenduDock.update** and **QuenduDock-Windows-x64.zip** together on the latest stable GitHub release. The ZIP must contain the same executable. Verify the live update with `cargo test --locked live_release -- --ignored`.

Only the public verification key is in this repository. The release key stays in the maintainer's Windows key store. If the private key is lost, users will need a manual upgrade to trust a replacement. Forks should set their own release URL and public key before distributing builds.
