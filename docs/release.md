# Release

How to cut a release, package locally, change the icon and set up signing. Linked from CLAUDE.md.

Packaging uses [cargo-packager](https://github.com/crabnebula-dev/cargo-packager); its config is
`[package.metadata.packager]` in `crates/skyelab-app/Cargo.toml`. Install it with `cargo install cargo-packager --locked`.

- **Cut a release:** bump `version` in the root `Cargo.toml`, commit, then tag `v<version>` and push the tag (the workflow fails if the two differ).
  **Nightly:** run `nightly.yml` by hand on main; it publishes `v<next>-nightly.<date>` as a pre-release ([docs/ci.md](ci.md)).
  Both attach `SHA256SUMS`; the updater refuses a download it doesn't list, so keep that step and never edit a published release's assets.
  Live-check the updater with `SKYELAB_UPDATE_FAKE=<tag>[,<tag>…]` (`none`: a repo with no release yet, `fail`: a check that fails), `SKYELAB_UPDATE_FAKE_DIR` (assets plus their `SHA256SUMS`, served slowly) and `SKYELAB_UPDATE_FAKE_APP` (a stand-in `.app` or AppImage to replace), debug builds only.
  `release.yml` packages (`package.yml`: `.dmg` arm64, NSIS `-setup.exe`, `.deb` + `.AppImage`) into a **draft** release. Check it, then publish it.
- **Locally (macOS):** `cargo packager --release -p skyelab-app -f app,dmg` writes `target/release/SkyeLab.app` and the `.dmg`.
  Prefix `CI=true` when the terminal has no Automation permission for Finder; that skips only the dmg window layout.
  `test/acceptance/packaging.sh all` checks the icons, release profile, Info.plist, code signature and workflow.
- **AppImage:** cargo-packager 0.11.8 caches AppRun as 0764 and appimagetool now rejects it, so `package.yml` first
  seeds its cache (`~/.cache/.cargo-packager/AppImage/AppRun-x86_64`) with the same file, checked by sha256 and 0755.
  Do the same before a local Linux `-f appimage` run, and drop the step once a cargo-packager release fixes it.
- **Icon:** see [the brand guide](design/brand.md). Edit `crates/skyelab-app/icons/icon.svg`, then run `scripts/icons.sh` on macOS (needs `cargo install resvg`).
- **Re-running** a tag's workflow makes a second draft; delete the stale draft first.
- **Signing:** without these repository secrets the macOS app is signed ad hoc (`signing-identity = "-"`, so the bundle
  verifies and keeps its identifier; Gatekeeper still asks on first open), and Windows is unsigned. Never commit them. Each set is all-or-nothing.
  - macOS, sign + notarize: the certificate set `APPLE_CERTIFICATE` (base64 Developer ID Application `.p12`),
    `APPLE_CERTIFICATE_PASSWORD`, `APPLE_SIGNING_IDENTITY` (e.g. `Developer ID Application: Name (TEAMID)`), plus one
    notarization login. The default is an App Store Connect API key: `APPLE_API_KEY` (the key ID), `APPLE_API_ISSUER`
    (the issuer ID) and `APPLE_API_KEY_P8` (the `.p8` file's text; the macOS leg writes it to a mode-600 file under
    `$RUNNER_TEMP` and deletes it after packaging). The alternative is an Apple ID: `APPLE_ID`, `APPLE_PASSWORD` (an
    app-specific password) and `APPLE_TEAM_ID`. When both logins are complete, the API key is used.
    cargo-packager 0.11.8 notarizes only the `.app`, so a "Notarize the dmg" step then submits the `.dmg` with
    `xcrun notarytool submit --wait` through the same login (either route), staples it (`xcrun stapler staple`) and
    checks it (`xcrun stapler validate`), before the API key file is removed. A rejected dmg fails the job and prints
    that submission's `notarytool log`. To check a release dmg: `xcrun stapler validate <dmg>` passes and
    `spctl -a -vv -t open --context context:primary-signature <dmg>` says `source=Notarized Developer ID`.
  - Windows, through [Azure Artifact Signing](https://learn.microsoft.com/azure/trusted-signing/) (public code-signing
    keys must live in an HSM, so a `.pfx` secret is not an option): `AZURE_CLIENT_ID`, `AZURE_CLIENT_SECRET`,
    `AZURE_TENANT_ID` (an app registration with the signer role), `AZURE_ARTIFACT_SIGNING_ENDPOINT`
    (e.g. `https://eus.codesigning.azure.net`), `AZURE_ARTIFACT_SIGNING_ACCOUNT`, `AZURE_ARTIFACT_SIGNING_CERTIFICATE_PROFILE`.
  - Linux packages are not signed.
