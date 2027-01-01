# QuenduDock desktop 0.2.0

This release uses the Windows edition's Rust media engine with a separate Electron interface on Linux and macOS. No browser tab or background HTTP control server is required.

## Linux

Choose x86_64 for Intel or AMD, aarch64 for 64-bit ARM. Both Linux packages include yt-dlp and Deno. Save files you have permission to use.

**Flatpak** is the easiest setup if you already use Flatpak. Set up Flathub for the Freedesktop runtime. From the directory containing the downloaded bundle, run

    flatpak install --user ./QuenduDock-$(uname -m).flatpak
    flatpak run com.quenduhub.QuenduDock

For an existing manual installation, add --reinstall to the install command. The bundle is hosted on GitHub. It uses the runtime's Python, FFmpeg and curl. Give the app access to other files or folders with the system picker. Portal support varies by desktop. Downloads is the default.

**AppImage** needs a modern Linux desktop with FUSE, GTK 3, Chromium user namespaces, Python 3.10+, curl, FFmpeg and ffprobe with H.264, AAC and MP3 support. Mark the downloaded file executable in Properties or run

    chmod +x QuenduDock-$(uname -m).AppImage
    ./QuenduDock-$(uname -m).AppImage

Use Flatpak if the desktop restricts sandbox creation. Leave system security settings enabled.

## macOS

Use arm64 for Apple silicon or x86_64 for Intel. Install the helpers using Homebrew.

    brew install yt-dlp ffmpeg deno

Unzip, move QuenduDock.app into Applications and open it. This preview is ad hoc signed and has no Apple notarization. Gatekeeper may block it. Verify the archive against the published SHA-256 before deciding whether to approve the app in System Settings → Privacy & Security.

## Using QuenduDock

- **Video** checks a public YouTube, Shorts or TikTok link. Choose MP4, silent MP4 or MP3. Drag the handles or enter times such as 0:05 and 0:20. Preview downloads a temporary copy. Save frame reads the highest advertised resolution. Access requires a seekable stream. Results depend on available formats and site restrictions.
- **Transcripts** previews captions, searches them and exports TXT, Markdown, PDF or Word. PDF uses Roboto Mono. Use UTF-8 text or Word for characters the font lacks. Paste a YouTube channel URL or @handle for a new-file goal or the entire channel. Keep the bracketed IDs and .quendudock-jobs directory for resume. Check report.log for interruptions.
- **Compression** converts local video to MP4 and checks the requested size in decimal MB. It leaves the original alone.
- **Slides** saves TikTok photos in a numbered ZIP without the soundtrack.
- **Batch** processes up to 100 unique links. Reopen Batch to retry failed lines. **History** retains 100 recent paths. Clearing the list keeps the files.
- **Settings** can check for GitHub releases on startup. Download and install updates manually. The Windows signed installer and update channel do not apply here.

## Privacy and updates

QuenduDock keeps preferences and paths in the desktop app's local user data, and channel journals in the selected destination. The media tools contact the source platform, media providers and caption services. Pasting a link can start a metadata request. Automatic release checks contact GitHub only if enabled. No account is needed. Temporary files can remain after a forced quit. Use current packages and keep external helpers updated.

## Build and verification

See .github/workflows/desktop.yml, desktop/test.sh and desktop/build.sh. The window uses the local desktop files, the icon artwork from assets, and the engine compiled from src. The two processes communicate over pipes. Native file dialogs, system fonts, preview controls and update installation differ from Windows. This preview was tested with generated media and offline fixtures. Live platform, codec, desktop portal and display server behavior can vary.
