# QuenduDock desktop 0.6.0

The interface and media engine run in one native Rust application. The window uses egui, the Windows artwork and the shared Rust export code. FFmpeg decodes previews and Rodio plays the audio.

## First use

Read the responsible use rules and choose **I agree and continue** to open the app. Declining exits without saving a decision. Your agreement is stored locally for this profile.

On macOS and AppImage, start a task and approve the prompt for missing media tools. QuenduDock downloads standalone [yt-dlp](https://github.com/yt-dlp/yt-dlp/releases/tag/2026.12.12), [FFmpeg and ffprobe](https://github.com/eugeneware/ffmpeg-static/releases/tag/b6.1.1) and, on Mac, [Deno](https://github.com/denoland/deno/releases/tag/v2.9.10) as needed. It verifies SHA-256 before running each download. Compression only needs the FFmpeg pair. No Homebrew, separate Python installation or administrator account is required.

The tools stay under ~/Library/Application Support/QuenduDock/tools on Mac or $XDG_CONFIG_HOME/QuenduDock/tools (normally ~/.config/QuenduDock/tools) on Linux. For a fresh download, close the app, remove the corresponding tools folder and retry the task. Existing tools on PATH can also be used.

## Linux

Choose x86_64 for Intel or AMD, aarch64 for 64-bit ARM. Both Linux packages include Deno. Flatpak also includes yt-dlp. Save files you have permission to use.

**Flatpak** is the easiest setup if you already use Flatpak. Set up Flathub for the Freedesktop runtime. From the directory containing the downloaded bundle, run

    flatpak install --user ./QuenduDock-$(uname -m).flatpak
    flatpak run com.quenduhub.QuenduDock

For an existing manual installation, add --reinstall to the install command. The bundle is hosted on GitHub. It uses the runtime's Python, FFmpeg and curl. Give the app access to other files or folders with the system picker. Portal support varies by desktop. Downloads is the default.

**AppImage** needs a modern Linux desktop with FUSE, OpenGL, ALSA, xdg-utils, an XDG file chooser portal, OpenSSL 3 and system CA certificates. Mark the downloaded file executable in Properties or run

    chmod +x QuenduDock-$(uname -m).AppImage
    ./QuenduDock-$(uname -m).AppImage

If FUSE is unavailable, use Flatpak or start the AppImage with --appimage-extract-and-run.

## macOS

Use arm64 for Apple silicon or x86_64 for Intel.

Open the DMG and drag QuenduDock.app to Applications. Eject the disk image and launch the installed copy. For automatic updates, use a writable Applications folder. The updater downloads a signed ZIP automatically. This preview is ad hoc signed and has no Apple notarization. Gatekeeper may block it. Verify the archive against the published SHA-256 before deciding whether to approve the app in System Settings → Privacy & Security.

### If Gatekeeper blocks the first launch

Only proceed if macOS cannot verify the developer or check the app, you obtained the installer from the [official site](https://dock.quenduhub.com/#macos) or the project’s GitHub release, and you trust it. If macOS reports damage or malware, stop.

1. Try to open QuenduDock from Applications and dismiss the warning.
2. Open **System Settings → Privacy & Security** and scroll to Security.
3. Choose **Open Anyway** next to QuenduDock, authenticate if prompted and confirm **Open**.

Keep Gatekeeper enabled. See [Apple’s instructions](https://support.apple.com/en-us/102445).

## Using QuenduDock

- **Video** checks a public YouTube, Shorts or TikTok link. Choose MP4, silent MP4 or MP3. Drag the handles or enter times such as 0:05 and 0:20. Preview downloads a temporary copy. Save frame reads the highest advertised resolution. Access requires a seekable stream. Results depend on available formats and site restrictions.
- **Transcripts** previews captions, searches them and exports TXT, Markdown, PDF or Word. PDF uses Roboto Mono. Use UTF-8 text or Word for characters the font lacks. Paste a YouTube channel URL or @handle for a new-file goal or the entire channel. Keep the bracketed IDs and .quendudock-jobs directory for resume. Check report.log for interruptions.
- **Compression** converts local video to MP4 and checks the requested size in decimal MB. It leaves the original alone.
- **Slides** saves TikTok photos in a numbered ZIP without the soundtrack.
- **Batch** processes up to 100 unique links. Reopen Batch to retry failed lines. **History** retains 100 recent paths. Clearing the list keeps the files.
- **Settings** lets you disable automatic installation or check and install now.

## App updates

Install 0.5.0 manually once if upgrading from an earlier preview. Starting with this version, QuenduDock checks GitHub at launch and every six hours by default. It verifies an Ed25519 signature covering the version, platform filename and SHA-256 digest before installing. Reopen the app to use the update. No background service runs when the app is closed.

Keep the AppImage or Mac bundle in a writable location such as ~/Applications. If an update fails, check Settings and retry or install the matching download manually. Flatpak starts a verified newer executable from its private configuration directory under QuenduDock/updates. The installed bundle version in your software center stays unchanged. Reinstall the bundle for changes to sandbox permissions, launcher or bundled tools. Manage the runtime with Flatpak. App updates do not refresh separately downloaded media tools.

## Privacy and updates

QuenduDock keeps preferences and paths in the desktop app's local user data, and channel journals in the selected destination. The media tools contact the source platform, media providers and caption services. Pasting a link can start a metadata request. Automatic release checks contact GitHub only if enabled. No account is needed. Temporary files can remain after a forced quit. Use current packages and keep external helpers updated.

## Build and verification

See .github/workflows/desktop.yml, desktop/test.sh and desktop/build.sh. Run cargo build --locked --release at the repository root. The window uses the Rust code under desktop and the engine under src. The preview decodes at 25 frames per second. Saved frames use the high-resolution stream. Native file dialogs, system fonts, preview controls and update installation differ from Windows. This preview was tested with generated media and offline fixtures. Live platform, codec, desktop portal and display server behavior can vary.
