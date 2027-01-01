# Microsoft Store submission

The GitHub version remains portable. The Store edition uses Microsoft Store servicing, separate settings and history, and the same default Videos folder. Its helper setup asks before downloading missing tools. Both builds require Windows x64.

## Build

Use PowerShell 7, Rust stable with the x64 MSVC target, Visual Studio C++ build tools and Windows SDK MakeAppx. From the repository root, run `pwsh -File store/build.ps1` for a local preview. Pass `-MakeAppx` with the full SDK tool path if it isn't on PATH. The preview identity is for inspection only.

1. [Register in Partner Center](https://learn.microsoft.com/en-us/windows/apps/publish/whats-new-individual-developer) and reserve QuenduDock as an MSIX app. Confirm that the name is available. If it differs, update both display names in the manifest.
2. Open Product identity. Supply the exact Package/Identity/Name, Package/Identity/Publisher and Package/Properties/PublisherDisplayName when building. Keep the assigned publisher string intact, including CN=.

```powershell
pwsh -File store/build.ps1 -IdentityName 'REPLACE' -Publisher 'CN=REPLACE' -PublisherDisplayName 'REPLACE'
```

3. Use only the MSIX under `target/msix/Store`. The fourth version component stays zero. Increase the stable Cargo version for each new submission. Microsoft signs accepted packages. Do not distribute unsigned previews to users.
4. Test an installed package in a private flight on a clean Windows x64 PC. Check launch, both helper consent choices, default and custom save folders, local compression, permitted online media, history, Store updates and uninstall. Verify the portable copy still updates independently. Review any certification feedback on downloaded dependencies.
5. Supply screenshots, the listing below, [privacy policy](https://github.com/andreigmn/QuenduDock/blob/main/PRIVACY.md), support link, age rating, availability and applicable rights declarations. Review before submitting.

## Listing draft

**QuenduDock** · Photo & video

Save permitted media, search captions and compress video on Windows.

Preview a clip, choose a quality and trim the part you need. Export audio or video, save a slideshow in order, or search a transcript and export it as text, PDF, Word or Markdown. Set a target size for local video compression while keeping your original file.

Use only media you own or have permission to save. Online features depend on public availability, captions and service restrictions. An internet connection is required for online features and initial tool setup. Missing tools are downloaded with permission. Playback requires Windows media components.

[Support](https://github.com/andreigmn/QuenduDock/issues) · [Homepage](https://dock.quenduhub.com/)

## Certification notes

QuenduDock is a native Rust Win32 desktop app. The runFullTrust capability lets it use Win32 windows, Media Foundation, user-selected files and child processes for local media conversion and online retrieval. It runs as the current user without requesting elevation. Setup may download yt-dlp, Node.js and FFmpeg tools from GitHub and nodejs.org after consent. Each downloaded package is checked against a pinned SHA-256 digest. The app does not replace its Store executable.

No account is needed. Open Compression, select an owned MP4, set a target and confirm setup if prompted. Verify the output and original. For Transcripts, paste a public video with permitted captions and search a word. Settings identifies the Microsoft Store edition and has no GitHub update controls.

[Microsoft packaging requirements](https://learn.microsoft.com/en-us/windows/apps/publish/publish-your-app/msix/app-package-requirements) · [Store policies](https://learn.microsoft.com/en-us/windows/apps/publish/store-policies)
