//! `cargo xtask package-macos`: builds `KScheduling.app` and a `.dmg`.
//!
//! Without a signing identity the app is signed ad hoc (it runs on this Mac and can be opened
//! on others by right-click, Open). For a build other people can open without that step set:
//!
//! - `KSCHED_SIGN_IDENTITY`: a "Developer ID Application: ..." identity from your keychain.
//! - `KSCHED_NOTARY_PROFILE`: a profile saved with `xcrun notarytool store-credentials`.
//!   When set (with an identity) the disk image is submitted to Apple and stapled.

use std::path::{Path, PathBuf};
use std::process::Command;

use anyhow::{Context, Result, bail};

use crate::brand;

const ICON_SVG: &str = include_str!("../../assets/brand/kscheduling-icon.svg");
pub const APP_NAME: &str = "KScheduling";
pub const BUNDLE_ID: &str = "co.ketcom.kscheduling";

/// `1.0.0-rc.1` -> `1.0.0` (macOS wants a plain dotted number).
pub fn plist_version(cargo_version: &str) -> String {
    cargo_version
        .split(['-', '+'])
        .next()
        .unwrap_or(cargo_version)
        .to_string()
}

/// The bundle's `Info.plist`.
pub fn info_plist(version: &str) -> String {
    let short = plist_version(version);
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>CFBundleName</key><string>{APP_NAME}</string>
  <key>CFBundleDisplayName</key><string>{APP_NAME}</string>
  <key>CFBundleIdentifier</key><string>{BUNDLE_ID}</string>
  <key>CFBundleExecutable</key><string>{APP_NAME}</string>
  <key>CFBundleIconFile</key><string>{APP_NAME}</string>
  <key>CFBundlePackageType</key><string>APPL</string>
  <key>CFBundleShortVersionString</key><string>{short}</string>
  <key>CFBundleVersion</key><string>{short}</string>
  <key>LSMinimumSystemVersion</key><string>11.0</string>
  <key>LSApplicationCategoryType</key><string>public.app-category.productivity</string>
  <key>NSHighResolutionCapable</key><true/>
  <key>NSSupportsAutomaticGraphicsSwitching</key><true/>
  <key>CFBundleDocumentTypes</key>
  <array>
    <dict>
      <key>CFBundleTypeName</key><string>{APP_NAME} Schedule</string>
      <key>CFBundleTypeRole</key><string>Editor</string>
      <key>LSHandlerRank</key><string>Owner</string>
      <key>CFBundleTypeIconFile</key><string>{APP_NAME}</string>
      <key>LSItemContentTypes</key><array><string>{BUNDLE_ID}.schedule</string></array>
    </dict>
    <dict>
      <key>CFBundleTypeName</key><string>{APP_NAME} Template</string>
      <key>CFBundleTypeRole</key><string>Editor</string>
      <key>LSHandlerRank</key><string>Owner</string>
      <key>CFBundleTypeIconFile</key><string>{APP_NAME}</string>
      <key>LSItemContentTypes</key><array><string>{BUNDLE_ID}.template</string></array>
    </dict>
  </array>
  <key>UTExportedTypeDeclarations</key>
  <array>
    <dict>
      <key>UTTypeIdentifier</key><string>{BUNDLE_ID}.schedule</string>
      <key>UTTypeDescription</key><string>{APP_NAME} Schedule</string>
      <key>UTTypeConformsTo</key><array><string>public.data</string></array>
      <key>UTTypeTagSpecification</key>
      <dict><key>public.filename-extension</key><array><string>ksched</string></array></dict>
    </dict>
    <dict>
      <key>UTTypeIdentifier</key><string>{BUNDLE_ID}.template</string>
      <key>UTTypeDescription</key><string>{APP_NAME} Template</string>
      <key>UTTypeConformsTo</key><array><string>public.data</string></array>
      <key>UTTypeTagSpecification</key>
      <dict><key>public.filename-extension</key><array><string>kstemplate</string></array></dict>
    </dict>
  </array>
  <key>NSHumanReadableCopyright</key><string>Copyright (c) 2026 Ketcom. MIT license.</string>
</dict>
</plist>
"#
    )
}

fn run(cmd: &mut Command, what: &str) -> Result<String> {
    let out = cmd.output().with_context(|| format!("cannot run {what}"))?;
    if !out.status.success() {
        bail!(
            "{what} failed:\n{}{}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        );
    }
    Ok(String::from_utf8_lossy(&out.stdout).into_owned())
}

fn copy_dir(from: &Path, to: &Path) -> Result<usize> {
    std::fs::create_dir_all(to)?;
    let mut n = 0;
    for entry in
        std::fs::read_dir(from).with_context(|| format!("cannot read {}", from.display()))?
    {
        let path = entry?.path();
        if path.is_file() {
            std::fs::copy(&path, to.join(path.file_name().expect("a file name")))?;
            n += 1;
        }
    }
    Ok(n)
}

pub struct Options {
    pub skip_build: bool,
    /// For this Mac's processor only: quicker, for trying things out.
    pub native: bool,
}

/// Apple Silicon and Intel.
const TARGETS: [&str; 2] = ["aarch64-apple-darwin", "x86_64-apple-darwin"];

#[allow(dead_code)]
pub struct Built {
    pub app: PathBuf,
    pub dmg: PathBuf,
}

/// Builds the `.app` and the `.dmg` under `<root>/target/macos`.
pub fn package_macos(root: &Path, options: &Options) -> Result<Built> {
    if !cfg!(target_os = "macos") {
        bail!("package-macos only runs on a Mac (it needs codesign, iconutil and hdiutil)");
    }
    let version = env!("CARGO_PKG_VERSION");
    let identity = std::env::var("KSCHED_SIGN_IDENTITY")
        .ok()
        .filter(|i| !i.trim().is_empty());
    let out = root.join("target/macos");
    let app = out.join(format!("{APP_NAME}.app"));
    if app.exists() {
        std::fs::remove_dir_all(&app).with_context(|| format!("cannot clear {}", app.display()))?;
    }
    if !options.skip_build {
        let mut build = Command::new("cargo");
        build.current_dir(root);
        build.args(["build", "--release", "--locked", "-p", "kscheduling"]);
        if !options.native {
            build.args(TARGETS.iter().flat_map(|t| ["--target", *t]));
        }
        run(
            &mut build,
            "cargo build --release (a universal app needs `rustup target add x86_64-apple-darwin aarch64-apple-darwin`, or use --native)",
        )?;
    }
    let binaries: Vec<PathBuf> = match options.native {
        true => vec![root.join("target/release/kscheduling")],
        false => TARGETS
            .iter()
            .map(|t| root.join(format!("target/{t}/release/kscheduling")))
            .collect(),
    };
    if let Some(missing) = binaries.iter().find(|b| !b.is_file()) {
        bail!(
            "{} not found: build first or drop --skip-build",
            missing.display()
        );
    }

    let (macos, resources) = (app.join("Contents/MacOS"), app.join("Contents/Resources"));
    std::fs::create_dir_all(&macos)?;
    std::fs::create_dir_all(&resources)?;
    // One program with the code for each processor.
    run(
        Command::new("lipo")
            .arg("-create")
            .args(&binaries)
            .arg("-output")
            .arg(macos.join(APP_NAME)),
        "lipo",
    )?;
    std::fs::write(app.join("Contents/Info.plist"), info_plist(version))?;
    std::fs::write(app.join("Contents/PkgInfo"), "APPL????")?;

    // Icon.
    let iconset = out.join(format!("{APP_NAME}.iconset"));
    brand::write_iconset(ICON_SVG, &iconset)?;
    run(
        Command::new("iconutil")
            .args(["-c", "icns"])
            .arg(&iconset)
            .arg("-o")
            .arg(resources.join(format!("{APP_NAME}.icns"))),
        "iconutil",
    )?;
    std::fs::remove_dir_all(&iconset)?;

    // Translations and the sample, found by the app next to its resources.
    let languages = copy_dir(&root.join("locales"), &resources.join("locales"))?;
    let samples = root.join("samples");
    if !samples.join("night-train.ksched").is_file() {
        crate::sample::write(&samples)?;
    }
    copy_dir(&samples, &resources.join("samples"))?;
    crate::guides::write(root, &resources.join("guides"))?;
    std::fs::copy(root.join("LICENSE"), resources.join("LICENSE"))?;
    std::fs::copy(
        root.join("ATTRIBUTION.md"),
        resources.join("ATTRIBUTION.md"),
    )?;

    // Sign.
    let mut sign = Command::new("codesign");
    sign.args(["--force", "--deep", "--options", "runtime", "--sign"])
        .arg(identity.as_deref().unwrap_or("-"));
    if identity.is_some() {
        sign.arg("--timestamp");
    }
    run(sign.arg(&app), "codesign")?;
    run(
        Command::new("codesign")
            .args(["--verify", "--deep", "--strict"])
            .arg(&app),
        "codesign --verify",
    )?;
    run(
        Command::new("plutil")
            .arg("-lint")
            .arg(app.join("Contents/Info.plist")),
        "plutil -lint",
    )?;

    // Disk image: the app and a shortcut to Applications.
    let stage = out.join("dmg-stage");
    if stage.exists() {
        std::fs::remove_dir_all(&stage)?;
    }
    std::fs::create_dir_all(&stage)?;
    run(Command::new("cp").arg("-R").arg(&app).arg(&stage), "cp")?;
    run(
        Command::new("ln")
            .args(["-s", "/Applications"])
            .arg(stage.join("Applications")),
        "ln",
    )?;
    let dmg = out.join(format!(
        "{APP_NAME}-{version}-macos-{}.dmg",
        match options.native {
            true => std::env::consts::ARCH,
            false => "universal",
        }
    ));
    if dmg.exists() {
        std::fs::remove_file(&dmg)?;
    }
    run(
        Command::new("hdiutil")
            .args([
                "create",
                "-volname",
                APP_NAME,
                "-fs",
                "HFS+",
                "-format",
                "UDZO",
                "-ov",
                "-srcfolder",
            ])
            .arg(&stage)
            .arg(&dmg),
        "hdiutil create",
    )?;
    std::fs::remove_dir_all(&stage)?;
    if let Some(id) = &identity {
        run(
            Command::new("codesign")
                .args(["--force", "--timestamp", "--sign", id])
                .arg(&dmg),
            "codesign (dmg)",
        )?;
        if let Ok(profile) = std::env::var("KSCHED_NOTARY_PROFILE") {
            run(
                Command::new("xcrun")
                    .args([
                        "notarytool",
                        "submit",
                        "--wait",
                        "--keychain-profile",
                        &profile,
                    ])
                    .arg(&dmg),
                "notarytool submit",
            )?;
            run(
                Command::new("xcrun").args(["stapler", "staple"]).arg(&dmg),
                "stapler staple",
            )?;
        }
    }
    let sum = run(
        Command::new("shasum").args(["-a", "256"]).arg(&dmg),
        "shasum",
    )
    .unwrap_or_default();
    println!(
        "built {} ({} translation files, signed {})",
        app.display(),
        languages,
        identity.as_deref().unwrap_or("ad hoc")
    );
    println!("built {}\n{}", dmg.display(), sum.trim());
    Ok(Built { app, dmg })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_plist_has_a_plain_version_and_the_bundle_keys() {
        assert_eq!(plist_version("1.0.0-rc.1"), "1.0.0");
        assert_eq!(plist_version("2.3.4"), "2.3.4");
        let plist = info_plist("1.0.0-rc.1");
        for needle in [
            "<key>CFBundleExecutable</key><string>KScheduling</string>",
            "<key>CFBundleIdentifier</key><string>co.ketcom.kscheduling</string>",
            "<key>CFBundleShortVersionString</key><string>1.0.0</string>",
            "<key>NSHighResolutionCapable</key><true/>",
            "<string>co.ketcom.kscheduling.schedule</string>",
            "<array><string>ksched</string></array>",
            "<array><string>kstemplate</string></array>",
        ] {
            assert!(plist.contains(needle), "missing {needle}");
        }
        assert!(!plist.contains("rc.1"));
    }
}
