# OxyStudio

OxyStudio is a desktop launcher for OxyBrush, OxyBrush Beta, and OxyCharacter. Each app has its own saved location, so you can launch stable and beta side by side.

## Launch an app

Select an app in the Applications dock. Click **Open** when it is ready, or click **Locate…** and choose its executable. On macOS you can enter the full path to an installed `.app` bundle in the location field. **Downloads** opens the app's GitHub releases. After installing an app, click **Rescan apps**. To clear a saved location, open **Change path** and click **Use automatic location**. A saved path that has moved or disappeared needs to be fixed or cleared before you can launch that app.

- **Windows** checks Program Files for the default OxyBrush and OxyBrush Beta installer paths. It also checks Local AppData and Program Files for OxyCharacter.
- **macOS** checks the system and user Applications folders. Keep both Brush channels installed by giving their bundles different names. The scanner checks the bundle's version information to tell the channels apart.
- **Linux** checks for `oxybrush-stable`, `oxybrush-beta`, and `oxycharacter` on `PATH`. Use **Locate…** for portable builds. For a Flatpak installation, point the launcher at an executable wrapper for the installed app.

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

Licensed under either the MIT or Apache 2.0 license.
