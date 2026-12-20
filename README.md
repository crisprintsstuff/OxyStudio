# OxyStudio

OxyStudio puts the Oxy suite in one desktop library. **Apps** contains OxyBrush, OxyBrush Beta, [OxyShape](https://github.com/crisprintsstuff/OxyShape) for SDF modeling and mesh baking, OxyCharacter, OxyDesigner, OxyPixel, and OxyLayer. **Tools** contains OxyConvert for packaging OxyBrush add-ons and OxyInspect for checking exported models and sprite sheets. See what’s installed, launch each product, and check for updates across both tabs. OxyBrush and OxyBrush Beta keep separate install locations so you can test them side by side.

![OxyStudio’s Apps tab with OxyShape installed and six other apps available](docs/images/launcher.png)

## Install OxyStudio

Get the [latest OxyStudio release](https://github.com/crisprintsstuff/OxyStudio/releases/latest). See what changed in [OxyStudio 0.0.9](docs/releases/v0.0.9.md).

| Platform | Packages |
| --- | --- |
| Windows 10/11 x64 | Run the setup executable or extract the portable ZIP. |
| macOS 11 or later | Open the universal DMG and drag OxyStudio into Applications. The app is ad-hoc signed. |
| Linux x86_64 | Extract the portable tarball or install the Flatpak with `flatpak install --user ./OxyStudio-0.0.9-linux-x86_64.flatpak`. |

The release includes `SHA256SUMS.txt` for all five downloads.

## Install and launch products

The **Apps** and **Tools** tabs put installed products first. **Needs attention** lists saved locations that no longer work. **Available** lists products you can install or locate.

Click **Install** beside a product in **Apps** or **Tools**. OxyStudio selects the newest available package for your platform from the product’s official GitHub repository and verifies its SHA-256 digest. OxyBrush, OxyDesigner, OxyPixel, OxyLayer, OxyConvert, and OxyInspect follow stable releases, OxyBrush Beta follows prereleases, and both OxyShape and OxyCharacter include prereleases. A new tag becomes installable once its verified package is available. On Windows, OxyLayer setup packages are available starting with OxyLayer 0.1.1. Use **Locate…** for an extracted portable copy.

- **Windows** opens the app’s official setup executable. Choose the install directory and any shortcut options in the wizard. OxyStudio detects the new location from the Windows installation record.
- **macOS** installs the app from its universal DMG.
- **Linux** installs the portable tarball. Use **Manage → Versions…** to choose an earlier release from the list of verified Linux packages.

OxyPixel includes the OxyPack sprite atlas tool under **File → Pack sprites…**.

Use **Check updates** to check the entire library. An orange dot marks each tab with an available update. **Update** appears beside a product when Studio knows the installed version and finds a newer verified package. **Open** launches the installed copy. **Manage → Versions…** shows the verified releases for each product, including for copies with an unknown version. Download progress stays visible in the bottom bar even when you switch tabs.

Managed apps live under `OxyStudio/Apps` in your local user data directory. After a successful upgrade OxyStudio removes older managed versions for that app. It preserves newer copies when you choose an earlier Linux release. Windows setup manages its own install directory. OxyCharacter uses its normal user data directory across managed updates.

## Reopen recent files

Select **Recent** to see the local file history from OxyBrush, OxyBrush Beta, and OxyCharacter. Each group preserves that app's order. Click **Open** to launch the file with the app or Brush channel that recorded it. **Refresh** rereads the histories, and Studio shows when a file is unavailable or its app needs to be located.

Compatible versions of OxyConvert also list opened scripts and saved packages. Studio reads app histories locally.

## Update OxyStudio

Open **Launcher updates…** to check for a new OxyStudio release. Automatic checks are off by default. Choose daily notifications or download updates automatically. OxyStudio verifies the download and waits for you to open it. Windows uses setup, macOS uses the disk image, and Linux opens the folder with the verified tarball. Update a Flatpak copy through Flatpak.

## Use an existing installation

Click **Open** beside a detected product, or **Locate…** and choose an executable. On macOS you can enter the full path to an installed `.app` bundle in the location field. **Manage** also offers release notes and lets you copy a saved location. Use **Rescan locations** after installing a product outside OxyStudio. To clear a saved path, choose **Manage → Change location… → Use automatic location**. If the saved executable moved, use **Fix location** to point OxyStudio to the new path.

- **Windows** checks official installation records, including custom locations. It also checks the default install folders.
- **macOS** checks the system and user Applications folders. A manually installed OxyShape alpha may show **Version unknown** because the bundle omits its prerelease suffix. Studio keeps the full version for managed installs. Keep both Brush channels installed by giving their bundles different names. The scanner checks the bundle's version information to tell the channels apart.
- **Linux** checks for `oxybrush-stable`, `oxybrush-beta`, `oxyshape`, `oxycharacter`, `oxydesigner`, `oxypixel`, `oxylayer`, `oxyconvert`, and `oxyinspect` on `PATH`. Use **Locate…** for portable builds. For an existing app installed through Flatpak, you can point the launcher at an executable wrapper. The OxyStudio Flatpak runs installed apps on the host and needs permission to start host processes. Enter the executable’s absolute host path to use an existing installation.

## Develop

Install [Rust via rustup](https://rustup.rs/) and run the commands from the repository root. The toolchain file pins Rust and the formatting and linting tools.

```sh
cargo run --locked
cargo fmt --all --check
cargo clippy --all-targets --locked -- -D warnings
cargo test --locked
```

On Debian or Ubuntu, install a C toolchain, `pkg-config`, `libgl1-mesa-dev`, `libwayland-dev`, `libxkbcommon-dev`, `libxcb-render0-dev`, `libxcb-shape0-dev`, and `libxcb-xfixes0-dev`. The file picker uses the desktop portal. Enter an absolute path directly if a file picker is unavailable.

`src/catalog.rs` defines the supported apps, installation discovery, and launch behavior. `src/studio_ui.rs` draws the library, `src/releases.rs` manages background checks, and `src/main.rs` manages saved locations.

## Release

Prepare the version, notes, and package metadata in a release PR. The release workflow checks the packages and uploads a `release-assets` artifact for review. After merging the PR, the maintainer creates the matching `v<version>` tag from `main` and publishes the GitHub release. That publication triggers a build that attaches the five packages and `SHA256SUMS.txt`. An empty release description is filled with the notes from the tagged commit. See [AGENTS.md](AGENTS.md) for the release checklist.

Licensed under either the MIT or Apache 2.0 license. See `LICENSE-FONTS` for the bundled fonts.
