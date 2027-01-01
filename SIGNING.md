# Code signing policy

The current portable release uses a signed update manifest. Its EXE does not yet have a public Authenticode signature. The Microsoft Store edition is in preparation. This project has not received a SignPath Foundation certificate.

The repository owner [andreigmn](https://github.com/andreigmn) maintains the release code. The proposed signing process assigns source review and signing approval to the owner. Review outside contributions, build scripts and the exact source commit before approving a release. Require MFA for GitHub and SignPath access. See the [privacy policy](PRIVACY.md).

## Portable release preparation

1. Run [Windows release preparation](.github/workflows/windows.yml) manually from main with signing off. It tests both variants and builds separate artifacts. No step publishes a release.
2. Before enabling signing, review the [Foundation terms](https://signpath.org/terms) and [apply](https://signpath.org/apply). Confirm eligibility of each bundled component. Current original artwork through 2.7.0 is MIT-licensed. Exclude any later restricted artwork from a Foundation build unless approved. Do not submit third-party media tools for signing.
3. After approval, follow the [SignPath GitHub integration](https://docs.signpath.io/trusted-build-systems/github). Restrict its GitHub App to this repo. Configure a trusted build for this workflow and branch, an artifact configuration matching the uploaded ZIP with a single QuenduDock.exe, and manual release approval. Restrict the GitHub environment `signpath` to main. Store a submitter-only token as environment secret `SIGNPATH_API_TOKEN`. Set environment variables `SIGNPATH_ORGANIZATION_ID`, `SIGNPATH_PROJECT_SLUG` and `SIGNPATH_SIGNING_POLICY_SLUG` with assigned values. Never upload the local updater key.
4. Run the workflow with signing enabled, review the source and approve in SignPath. Verify the returned EXE's signature, timestamp and expected publisher. Once active, publish the required provider attribution and actual review roles here, on the homepage and on the release download page.
5. For a new version, extract only the verified EXE from portable-signed into a clean checkout of the exact workflow commit. Run `pwsh -File sign-release.ps1` locally and then `cargo test --locked signed_release -- --ignored`. Create the release ZIP with that same EXE and notices. Do not rebuild, edit resources or sign the EXE again after generating the manifest. Publish the three matching files together and test `cargo test --locked live_release -- --ignored`.

Store packages follow the [separate submission process](store/README.md). Never publish a Store build as a GitHub update.
