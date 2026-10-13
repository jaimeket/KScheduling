# Packaging (macOS)

```sh
cargo xtask package-macos          # builds in release mode, then packages
cargo xtask package-macos --skip-build
```

It makes, under `target/macos/`:

- `KScheduling.app`: the program, the icon (made from `assets/brand/kscheduling-icon.svg`),
  `Info.plist`, and in `Contents/Resources` the translations, the sample schedule and script,
  the license and the attributions;
- `KScheduling-<version>-macos-<arch>.dmg`: the app and a shortcut to `/Applications`, and the
  SHA-256 of the disk image is printed.

The app is built for the machine's architecture (`aarch64` on Apple silicon). A universal binary
is not made yet.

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

`.github/workflows/release.yml` builds the disk image on a macOS runner when a `v*` tag is
pushed and attaches it to a draft release. To sign there, add the identity as a certificate in
the runner keychain and set the two variables above as secrets. That workflow has not run yet.

## Not done yet

Windows installer, Linux AppImage or Flatpak, a universal macOS binary, opening a `.ksched` by
double-clicking it in Finder (a file named on the command line does open), and automatic updates.
These are listed under "Future" in `plan.md`.
