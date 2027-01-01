# QuenduDock desktop preview 0.1

Save single public YouTube and TikTok videos as MP4 or MP3. Choose a maximum video height and optional start and end times in whole seconds. Cuts can align to nearby keyframes. Use only material you have permission to save.

## Linux

Choose x86_64 for Intel or AMD, aarch64 for 64-bit ARM. With Flatpak and Flathub configured, open the matching .flatpak file in your software center or run these commands from the download directory.

    flatpak install --user ./QuenduDock-$(uname -m).flatpak
    flatpak run com.quenduhub.QuenduDock

This standalone bundle uses the Freedesktop 25.08 runtime and includes yt-dlp and Deno. It needs network and Downloads access. Install newer bundles manually. It is not listed on Flathub.

Alternatively extract the Linux tar.gz, install current yt-dlp with EJS, Deno, FFmpeg (including ffprobe) and xdg-utils, and run ./quendudock in a terminal.

## macOS

Use arm64 for Apple silicon or x86_64 for Intel. Install the helpers using Homebrew.

    brew install yt-dlp ffmpeg deno

Unzip, move QuenduDock.app to Applications and open it. This preview has an ad hoc signature and no Apple notarization. Gatekeeper may block it. Verify the archive against the published SHA-256 before deciding whether to approve the app in System Settings → Privacy & Security. Leave system protections enabled.

## Using the preview

Your default browser opens a local session on 127.0.0.1. The local process runs yt-dlp and FFmpeg and saves to Downloads/QuenduDock. The tools contact the media site and its providers. Browser history and partial files can remain. Choose Quit to exit. Closing the tab ends the session after ten idle minutes. If a browser does not open, launch from a terminal and use the printed session link. Keep it private.

Use a direct public video link. Availability depends on the site, region and installed tools. Existing matching files are skipped. The preview lacks the Windows player, frame capture, transcript tools, compression, slideshows, batch queue, persistent history and updater.

## Building

From this directory on Linux or macOS with Go 1.27.5, run go test ./... and go build . for the standalone executable. See the Desktop preview workflow for packaging and integration tests.
