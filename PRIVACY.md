# QuenduDock privacy policy

QuenduDock runs on your PC. It does not require a QuenduDock account or include developer analytics. The app does not send your local videos, history or exported transcripts to the developer.

## Responsible use agreement

QuenduDock saves the accepted rules version in responsible-use.txt in your local app profile. It does not send your decision to the developer. If you decline, the app exits and asks again next time.

## Linux and macOS desktop preview

The desktop window and Rust media engine run in one process. FFmpeg sends preview pixels and audio samples through local pipes. It stores preferences, the selected folder and recent paths under the app’s user data directory. When saving a frame from a direct stream, a temporary loopback connection relays byte ranges to FFmpeg on the same device. The preview uses local or bundled tools. With your approval, the AppImage and Mac app download missing media tools from GitHub Releases and store them under QuenduDock’s user data directory. By default, QuenduDock contacts GitHub at launch and every six hours to check for and install signed app updates. Turn this off in Settings or request an update there at any time. Windows setup and update details below apply to the Windows edition.

## Local files

QuenduDock saves media and exports to your selected folder. It stores preferences, downloaded tools and up to 100 recent media paths on this PC. Use Clear history to remove recent paths. Clearing history leaves your files in place. Delete saved files and channel reports separately in Explorer. Channel exports store progress in .quendudock-jobs inside the channel folder. Preview and processing can create temporary copies. Saving a frame requests media ranges or segments and can keep the stream URL and headers in memory for up to five minutes. Compression runs locally once the tools are available.

## Network connections

- When you request media, captions or channel information, the app and its tools contact [YouTube and Google](https://policies.google.com/privacy) or [TikTok](https://www.tiktok.com/legal/privacy-policy) and their content delivery providers. These services receive the requested identifiers, IP address and ordinary request information. A preview or trim can download the full video.
- Missing media tools can be downloaded from [GitHub](https://docs.github.com/en/site-policy/privacy-policies/github-general-privacy-statement) and [Node.js](https://openjsf.org/privacy). The Store edition asks before this setup. The direct edition checks GitHub for updates at launch and every six hours when automatic updates are enabled. You can turn these checks off in Settings. Microsoft manages Store updates under its [privacy statement](https://privacy.microsoft.com/privacystatement).
- Selecting the community link opens [Discord](https://discord.com/privacy). These third parties handle requests under their own privacy policies.

For questions, contact [the maintainer](https://github.com/andreigmn) through [project support](https://github.com/andreigmn/QuenduDock/issues). Issues are public. Omit private links, personal file paths and media.
