# OxyStudio

OxyStudio is a desktop launcher for OxyBrush, OxyBrush Beta, and OxyCharacter. Each app has its own saved location, so you can launch stable and beta side by side.


![OxyStudio with OxyBrush selected and ready to open](docs/images/launcher.png)

## Install OxyStudio

Get the [latest OxyStudio release](https://github.com/crisprintsstuff/OxyStudio/releases/latest).

| Platform | Packages |
| --- | --- |
| Windows 10/11 x64 | Run the setup executable or extract the portable ZIP. |
| macOS 11 or later | Open the universal DMG and drag OxyStudio into Applications. The app is ad-hoc signed. |
| Linux x86_64 | Extract the portable tarball or install the Flatpak with `flatpak install --user ./OxyStudio-0.0.2-linux-x86_64.flatpak`. |

The release includes `SHA256SUMS.txt` for all five downloads.

## Install and launch apps

Select OxyBrush, OxyBrush Beta, or OxyCharacter and click **Install latest**. OxyStudio uses the app’s official GitHub release and verifies the download against its SHA-256 digest. OxyBrush follows stable releases, OxyBrush Beta follows prereleases, and OxyCharacter includes alpha releases.

- **Windows** opens the app's official setup executable. Choose the install directory and any shortcut options in the wizard. OxyStudio detects the new location from the Windows installation record.
- **macOS** installs the app from its universal DMG.
- **Linux** installs the portable tarball. Use **Versions…** to choose an older release from the list of verified Linux packages.

After installing, click **Check for updates** to compare the installed version with the latest available package. The app stays installed until you choose to update. On Linux the update dialog also lists earlier versions. A manually located copy may have an unknown version.

![OxyStudio showing earlier Linux versions](docs/images/linux-versions.png)

![OxyStudio offering an update from OxyBrush 4.2.3 to 4.2.4](docs/images/app-update.png)

Managed apps live under `OxyStudio/Apps` in your local user data directory. After a successful upgrade OxyStudio removes older managed versions for that app. It preserves newer copies when you choose an earlier Linux release. Windows setup manages its own install directory. OxyCharacter uses its normal user data directory across managed updates.

## Update OxyStudio

Open **Launcher updates…** to check for a new OxyStudio release. Automatic checks are off by default. Choose daily notifications or download updates automatically. OxyStudio verifies the download and waits for you to open it. Windows uses setup, macOS uses the disk image, and Linux opens the folder with the verified tarball. Update a Flatpak copy through Flatpak.

## Use an existing installation

Select an app in the Applications dock. Click **Open** when it is ready, or click **Locate…** and choose its executable. On macOS you can enter the full path to an installed `.app` bundle in the location field. **Releases** opens the app's GitHub releases. After installing an app, click **Rescan apps**. To clear a saved location, open **Change path** and click **Use automatic location**. A saved path that has moved or disappeared needs to be fixed or cleared before you can launch that app.

- **Windows** checks official installation records, including custom locations. It also checks the default install folders.
- **macOS** checks the system and user Applications folders. Keep both Brush channels installed by giving their bundles different names. The scanner checks the bundle's version information to tell the channels apart.
- **Linux** checks for `oxybrush-stable`, `oxybrush-beta`, and `oxycharacter` on `PATH`. Use **Locate…** for portable builds. For an existing app installed through Flatpak, you can point the launcher at an executable wrapper. The OxyStudio Flatpak runs installed apps on the host and needs permission to start host processes. Enter the executable’s absolute host path to use an existing installation.

## Develop

Install [Rust via rustup](https://rustup.rs/) and run the commands from the repository root. The toolchain file pins Rust and the formatting and linting tools.

```sh
cargo run --locked
cargo fmt --all --check
cargo clippy --all-targets --locked -- -D warnings
cargo test --locked
```

On Debian or Ubuntu, install a C toolchain, `pkg-config`, `libgl1-mesa-dev`, `libwayland-dev`, `libxkbcommon-dev`, `libxcb-render0-dev`, `libxcb-shape0-dev`, and `libxcb-xfixes0-dev`. The file picker uses the desktop portal. Enter an absolute path directly if a file picker is unavailable.

`src/catalog.rs` defines the supported apps, installation discovery, and launch behavior. `src/studio_ui.rs` draws the workspace, and `src/main.rs` manages saved locations.

## Release

Prepare the version, notes, and package metadata in a release PR. The release workflow checks the packages and uploads a `release-assets` artifact for review. After merging the PR, the maintainer creates the matching `v<version>` tag from `main` and publishes the GitHub release. That publication triggers a build that attaches the five packages and `SHA256SUMS.txt`. An empty release description is filled with the notes from the tagged commit. See [AGENTS.md](AGENTS.md) for the release checklist.

Licensed under either the MIT or Apache 2.0 license. See `LICENSE-FONTS` for the bundled fonts.
