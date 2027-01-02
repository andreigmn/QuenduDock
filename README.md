<img src="assets/badge128.png" alt="QuenduDock mascot" width="88">

# QuenduDock

QuenduDock is a free, open-source desktop app written in Rust for Windows, macOS and Linux. Trim clips, capture frames, compress video and export captions on your computer without uploading media to a cloud processing service. Online sources, tool downloads and update checks use the internet.

[Website and downloads](https://dock.quenduhub.com/#downloads) · [Mac installation help](desktop/README.md#macos) · [Privacy](PRIVACY.md)

**Respect creators’ rights.** Only download media you own or have permission to save, and follow the platform’s terms. Public access and attribution alone don’t grant permission. Check your rights to the video, music, images and captions before sharing or monetizing them. Never bypass access controls or present someone else’s work as your own. [Responsible use](https://dock.quenduhub.com/#responsible-use)

On first launch, choose whether to agree to the responsible use rules. Declining exits the app. Each profile saves acceptance locally, including when you upgrade from a version that didn’t ask.

## Linux and macOS · Desktop 0.7.0 preview

[Download AppImage, Flatpak or Mac DMG](https://github.com/andreigmn/QuenduDock/releases/tag/desktop-v0.7.0) · [Installation and requirements](desktop/README.md)

Linux and macOS share the Windows Rust media engine. The native Rust window uses egui and the Windows artwork. It includes Video, Transcripts, Compression and Slides, plus batch processing, history, file dialogs, themes, preview and frame capture. Choose x86_64 for Intel or AMD, aarch64 for 64-bit ARM Linux, or arm64 for Apple silicon. On Mac and AppImage, approve missing media tools on first use. QuenduDock verifies the downloads and keeps them for future tasks. Flatpak uses bundled tools and its runtime. Install 0.5.0 once to enable signed automatic updates. QuenduDock checks GitHub at launch and every six hours by default. Reopen to use the new version. See [app updates](desktop/README.md#app-updates) for Flatpak details and opt-out instructions. The instructions below describe the Windows edition.

## Native Windows · v2.10.0

[Download the Windows x64 ZIP](https://github.com/andreigmn/QuenduDock/releases/latest/download/QuenduDock-Windows-x64.zip) and extract it to a writable folder. Run the included **QuenduDock.exe**. The Rust interface uses Win32, GDI+ and Windows Media Foundation. No embedded browser or WebView2 runtime is required. Media playback requires the Windows media components. Your history, helper tools and update settings carry over from earlier versions. Its appearance preference is stored in %LOCALAPPDATA%\QuenduDock\appearance.txt. It starts in System mode. This release checks for signed stable updates.

Save permitted YouTube videos, Shorts and public TikTok videos as MP4, silent MP4 or MP3 files. Choose a resolution, set optional trim times, and save the result on your PC.

**Windows 10 or 11 x64** · **Rust and Win32** · **[MIT code](LICENSE)** · **[Brand policy](BRANDING.md)**

## Save a frame

Choose **Save frame** in the regular or fullscreen video preview. Playback pauses and the app saves a timestamped PNG using the highest advertised resolution, independent of the MP4 setting. It requests ranges or segments near the playhead. Transfer size varies and streams without seek support may fail. Playback still uses a temporary preview.

## Local compression and appearance

Choose **Compression** and select a video from this PC. Enter a maximum of 1–2,000 MB (decimal), use a preset or drag the slider. Choose the output folder and press **Compress MP4**. Select **Eco** to reduce CPU and memory use, **Balanced** (default) for everyday use or **Performance** to prioritize speed. QuenduDock uses single-pass H.264 with size checks and retries and keeps the first audio track as AAC when present. It may reduce resolution to meet the limit. The original stays untouched. Already-small files are skipped. FFmpeg may need to download on first use.

Use **Join the Discord** in the header to open the community invite. The appearance menu in the top right follows Windows by default. Choose **Light** or **Dark** for a remembered override, or **System** to follow Windows again.

[Join our Discord server](https://discord.gg/jqWfQ6aTCs)

## Roadmap

These features are planned, with no release dates yet.

- [x] Signed automatic update installation for Linux and macOS
- [ ] Download media from X posts

## Using QuenduDock

1. Open **QuenduDock.exe**.
2. Paste a YouTube, Shorts or TikTok video link. The app checks available resolutions and requests the thumbnail. **Play preview** loads a temporary full-length copy at a lower quality when available. **Play selection** starts at your trim point. Saving downloads the selected quality separately.
3. Choose a quality. Keep the default times for the full video or set a range. For example, enter `0:05` and `0:20` to save a 15-second clip.
4. Choose **MP4**, **MP4 · No sound** or **MP3 · Audio only** under Export and click the save button. Use **Open folder** to find it in your Videos folder under QuenduDock, or select **Change** to choose another folder.

**Batch** accepts up to 100 links, one per line. It skips exact duplicates and saves full videos at the best available quality or exports MP3 at 192 kbps. After partial failures, reopen Batch to retry the remaining links.

**History** lists the last 100 media downloads. File paths are stored locally in `%LOCALAPPDATA%\QuenduDock\history.json`. Clear history removes the list and keeps your media.

Use only media you have permission to download. The app handles one finished video at a time. Live streams and videos requiring sign-in may be unavailable.

### Transcripts

Choose **Transcripts** and paste a YouTube video, Short or public TikTok video. YouTube transcript requests prefer IPv4 and can retry using the default connection. Preview and search available captions, toggle timestamps, copy the full transcript or download TXT, PDF, Word (.docx) or Markdown. Search filters only the preview. QuenduDock uses published or automatic caption tracks. It does not generate captions from audio. Availability depends on the platform and region. PDF uses the Windows Consolas font. For text outside its character coverage, use Word or UTF-8 text.

### TikTok slideshows

Choose **Slides**, paste a public TikTok photo link and select **Download ZIP**. Full photo links pasted in Video open Slides automatically. For short share links, choose Slides first. Images are numbered in post order. If a slide is unavailable, the app discards the incomplete archive. No soundtrack is included.

### YouTube channels in Transcripts

Paste a YouTube channel link such as `https://www.youtube.com/@YouTube` and choose a preset, **Custom** or **Entire channel**, then **Download transcripts**. A numeric goal counts new TXT files. QuenduDock can scan more uploads to skip missing captions and existing files. Select **Change** before starting to choose the parent folder.

QuenduDock saves a UTF-8 text file per captioned video in a **Transcripts - …** subfolder. Each file includes the title, link and caption text. It first checks for original English automatic captions, then checks other available captions for unmatched videos. Two workers process small batches with no fixed delay between videos. **Open folder** opens the channel folder directly. It downloads no video or audio for this task and cannot transcribe videos without captions.

Choose **Cancel** to stop. Use the same channel, goal and folder to resume. Keep the .quendudock-jobs folder alongside your exports so the app remembers progress. Keep the video ID in brackets at the end of each filename. Check **report.log** for missing captions or errors. Download speed depends on YouTube and the network. If YouTube limits requests, wait before resuming.

## Updates

Use **Settings → Check for updates** to check GitHub on demand, even with automatic updates disabled. Automatic checks run at launch and every six hours. It never needs a startup task or an administrator account. Turn off **Automatic updates** under Settings to disable scheduled checks and installation on exit. This setting is saved in your Windows profile.

If a newer release is available, the app verifies an ECDSA P-256 signature on the version and SHA-256 digest, downloads the executable, and checks its digest. Starting with v2.6.0, a verified update prompts you when the app is idle. Choose **Update & restart** to install immediately or **Later** to defer. With automatic updates enabled, deferred updates install on normal exit. You can reopen the prompt from Settings. Earlier versions install on normal exit. Keep the app in a writable folder. The previous executable stays beside it with a versioned `.previous` extension. Early exits and offline checks retry on a later launch. This updates QuenduDock itself, not the external tools. Users of v2.0.0 and v2.1.0 need to download the latest ZIP once, extract it, and open **QuenduDock.exe**.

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
- `src/desktop.rs` handles tasks, history and TikTok links.
- `src/native.rs` handles native controls, input, window events and theme changes.
- `src/layout.rs` and `src/paint.rs` draw the interface from the bundled assets.
- `src/player.rs` loads Media Foundation on demand for playback.
- `Cargo.lock` pins the Rust dependencies.
- `assets/` contains the mascot at each Windows icon size.

## License and dependencies

You may use the [MIT-licensed code](LICENSE) to build and sell your own app. Give it a distinct name and visual identity. See the [brand policy and fork checklist](BRANDING.md) for artwork rights, attribution and rebranding. Third-party software retains its own licenses. The external tools are downloaded separately from [yt-dlp](https://github.com/yt-dlp/yt-dlp/releases/tag/2026.12.12), [Node.js](https://nodejs.org/dist/v26.14.0/) and [Gyan's FFmpeg builds](https://github.com/GyanD/codexffmpeg/releases/tag/9.1).

## Code signing policy

Read the [code signing policy](SIGNING.md), [privacy policy](PRIVACY.md) and [Microsoft Store build guide](store/README.md). GitHub downloads remain available. The current portable EXE has a signed update manifest and no public Windows publisher signature.

## Publishing an update

For Linux and macOS, update desktop/Cargo.toml, Cargo.lock, desktop/Info.plist and the guides. Push desktop-rust and wait for all four Rust desktop jobs to pass. Fast-forward main to that exact commit. Run Prepare desktop release draft on main with the successful run ID and numeric version. The workflow signs the six installers and two Flatpak app payloads with the DESKTOP_UPDATE_KEY secret. Keep this key paired with desktop/update.pub for installed clients. Verify the draft, keep it a prerelease and leave Windows as Latest. Publish all signatures and downloads together.

For Windows, bump the version in Cargo.toml, Cargo.lock and theme.ps1. Run the tests and build, then use `pwsh -File ./sign-release.ps1` on the release maintainer's Windows account. Run `cargo test --locked signed_release -- --ignored` to validate the signature. Publish the exact signed build as **QuenduDock.exe**, **QuenduDock.update** and **QuenduDock-Windows-x64.zip** together on the GitHub release. Mark beta versions as prereleases. The ZIP must contain the same executable. Verify the live update with `cargo test --locked live_release -- --ignored`.

Only the public verification key is in this repository. The release key stays in the maintainer's Windows key store. If the private key is lost, users will need a manual upgrade to trust a replacement. Forks should set their own release URL and public key before distributing builds.
