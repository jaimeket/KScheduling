# Packaging (macOS)

```sh
rustup target add aarch64-apple-darwin x86_64-apple-darwin   # once
cargo xtask package-macos            # builds in release mode, then packages
cargo xtask package-macos --native   # for this Mac's processor only: quicker
cargo xtask package-macos --skip-build
```

It makes, under `target/macos/`:

- `KScheduling.app`: the program, the icon (made from `assets/brand/kscheduling-icon.svg`),
  `Info.plist`, and in `Contents/Resources` the translations, the sample schedule and script,
  the guides (from `docs/`, as web pages), the license and the attributions;
- `KScheduling-<version>-macos-universal.dmg` (or `-<arch>` with `--native`): the app and a shortcut to `/Applications`, and the
  SHA-256 of the disk image is printed.

The app is universal: one program with the code for Apple silicon and for Intel Macs.

`Info.plist` says that `.ksched` and `.kstemplate` files belong to the app, so a double-click opens them.
macOS learns that when the app is copied to Applications or first opened. It passes the file in an
Apple event, which `crates/ksched-macos` receives.

## Signing

With no identity the app is signed **ad hoc**. It runs on the Mac that built it. On another Mac,
Gatekeeper blocks it until the user right-clicks it and chooses Open, once.

For a build anyone can open, you need an Apple Developer ID:

```sh
export KSCHED_SIGN_IDENTITY="Developer ID Application: Your Name (TEAMID)"
# one-time: store notarization credentials in the keychain
xcrun notarytool store-credentials ksched-notary --apple-id you@example.com --team-id TEAMID
export KSCHED_NOTARY_PROFILE=ksched-notary
cargo xtask package-macos
```

With an identity the app and the disk image are signed with the hardened runtime and a secure
timestamp. With a notary profile too, the disk image is submitted to Apple, the command waits for
the result, and the ticket is stapled to the image.

Check a build:

```sh
codesign --verify --deep --strict --verbose=2 target/macos/KScheduling.app
spctl --assess --type execute --verbose target/macos/KScheduling.app   # accepted once notarized
hdiutil verify target/macos/*.dmg
```

## Releases

`.github/workflows/release.yml` builds the disk image on a macOS runner and attaches it to a
draft release. Start it by hand, on the tag to release (Actions > Release > Run workflow). To sign there, add the identity as a certificate in
the runner keychain and set the two variables above as secrets. That workflow has not run yet.

## Not done yet

Windows installer, Linux AppImage or Flatpak, and automatic updates.
These are listed under "Future" in `plan.md`.
