<p align="center">
  <img src="assets/icons/256x256.png" alt="Oxbench icon" width="112">
</p>

<h1 align="center">Oxbench</h1>

<p align="center">
  <b>A Rust-made workbench for developers.</b><br>
  Sixteen everyday tools in one fast desktop app. Offline by design: nothing leaves your machine.
</p>

<p align="center">
  <a href="https://github.com/zahedul/oxbench/actions/workflows/ci.yml"><img src="https://github.com/zahedul/oxbench/actions/workflows/ci.yml/badge.svg" alt="CI"></a>
  <a href="https://github.com/zahedul/oxbench/releases"><img src="https://img.shields.io/github/v/release/zahedul/oxbench?include_prereleases&label=release" alt="Latest release"></a>
  <img src="https://img.shields.io/badge/platforms-macOS%20%7C%20Windows%20%7C%20Linux-informational" alt="macOS, Windows and Linux">
  <img src="https://img.shields.io/badge/built%20with-Rust%20%2B%20egui-b7410e" alt="Built with Rust and egui">
  <img src="https://img.shields.io/badge/license-MIT-green" alt="MIT licence">
</p>

<p align="center">
  <a href="#download">Download</a> ·
  <a href="#tools">Tools</a> ·
  <a href="#screenshots">Screenshots</a> ·
  <a href="docs/user-guide.md">User guide</a> ·
  <a href="docs/developer-guide.md">Developer guide</a>
</p>

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/images/home-dark.png">
  <img src="docs/images/home-light.png" alt="Oxbench home: favorites, recently used tools and the sidebar with every tool">
</picture>

## Why Oxbench

| | |
|---|---|
| **Offline** | Every tool runs on your device. No accounts, no telemetry, no tool makes a network call. |
| **Private** | The Vault and Saved Clips are encrypted with AES-256-GCM; copied secrets clear themselves from the clipboard. |
| **Native** | A Rust desktop app with no browser engine inside, built on egui. |
| **Keyboard first** | ⌘K finds any tool, ⌘1 to ⌘9 open your favorites, and a global shortcut brings Oxbench forward from any app. |
| **Two themes** | Warm light paper with a green accent, or near-black with an orange one. |

## Download

Installers for macOS (`.dmg`, Apple Silicon and Intel), Windows (`-setup.exe`) and Linux
(`.deb`, `.AppImage`) are on the [releases page](https://github.com/zahedul/oxbench/releases).
To build from source, see [Commands](#commands).

## The name

**Ox** + **bench**:

- **Ox** is short for *oxide*. Rust is iron oxide, and "ox" is a common nod to Rust in the
  names of Rust projects.
- **Bench** as in *workbench*: one surface with every everyday developer tool laid out on it.

## Documentation

- [User guide](docs/user-guide.md): every tool, shortcut and setting, and where your data lives
- [Developer guide](docs/developer-guide.md): architecture, adding a tool, styling, testing and releases

## Tools

| Category | Tools |
|---|---|
| Data & network | JSON Viewer, Epoch Converter, Text Compare, Markdown Previewer, IP / CIDR Calculator |
| Security | JWT Decoder, Hash Generator, Password Generator, Bcrypt, Key Pair Generator, Vault, Saved Clips |
| Generators | UUID / ULID, Random String, QR Generator, Lorem Ipsum |

Everything runs on this device; no tool makes a network call.

## Screenshots

<table>
  <tr>
    <td width="50%"><img src="docs/images/json-tree-dark.png" alt="JSON Viewer formatting JSON with a collapsible tree"></td>
    <td width="50%"><img src="docs/images/compare-side-light.png" alt="Text Compare showing two configs side by side with word highlights"></td>
  </tr>
  <tr>
    <td align="center"><b>JSON Viewer</b>: format, validate, query and browse as a tree</td>
    <td align="center"><b>Text Compare</b>: side by side or inline, down to the word</td>
  </tr>
  <tr>
    <td><img src="docs/images/vault-dark.png" alt="The Vault listing logins, API keys, SSH keys and more, with a database open"></td>
    <td><img src="docs/images/vault-new-ssh-key-light.png" alt="Adding an SSH key to the Vault, with the public key read from the private key"></td>
  </tr>
  <tr>
    <td align="center"><b>Vault</b>: logins, keys and secrets, encrypted on your device</td>
    <td align="center"><b>Vault forms</b>: fields shaped for each type of secret</td>
  </tr>
  <tr>
    <td><img src="docs/images/vault-new-wifi-dark.png" alt="Saving a Wi-Fi network with a QR code to join it"></td>
    <td><img src="docs/images/palette-light.png" alt="The command palette searching every tool"></td>
  </tr>
  <tr>
    <td align="center"><b>Wi-Fi</b>: a QR code phones scan to join</td>
    <td align="center"><b>Command palette</b>: ⌘K to reach any tool</td>
  </tr>
</table>

The screenshots are rendered by the app's own UI tests with sample data; see
[Commands](#commands) to render them yourself.

## Finding your way

- **Sidebar**: every tool, grouped by category. Pinned favorites sit at the top.
- **Home**: your favorites and the tools you opened most recently. The sidebar already lists
  every tool, so Home doesn't repeat them.
- **Favorites**: pin up to nine with the star on a tool's page, then open them with ⌘1 to ⌘9
  (Ctrl+1 to Ctrl+9 on Windows and Linux).
- **Command palette**: ⌘K (Ctrl+K) searches every tool by name or what it does.
- **Themes**: light and dark, switched from the button at the top right.

Each page has faint background artwork: a line drawing of what the tool does (braces for the
JSON viewer, a clock for epoch times, a padlock for passwords) and soft waves along the
bottom. Home's tool cards carry the same drawing in miniature. It is drawn in code
(`crates/oxbench-app/src/style/motifs.rs` and `page_art.rs`), not shipped as images.

## Layout

One crate, `crates/oxbench-app`, with four folders under `src/`:

- `components/`: reusable UI, from the top bar, sidebar and command palette to buttons and cards
- `panels/`: the screens, home and one folder per tool
- `backend/`: everything that isn't drawing: each tool's logic with its unit tests, settings,
  files, background tasks, update checks, tray and global shortcut
- `style/`: colours, fonts, icons and artwork

## Commands

| Command | Purpose |
|---|---|
| `cargo run -p oxbench-app` | Run the app |
| `cargo test` | Run all tests |
| `cargo clippy --all-targets -- -D warnings` | Lint |
| `cargo fmt` | Format |
| `cargo build --release` | Optimised binary in `target/release/oxbench` |
| `OXBENCH_SCREENSHOT_DIR=/tmp/shots cargo test -p oxbench-app render_screenshots -- --ignored` | Render the UI to PNGs (both themes) for review |

## Desktop integration

- **Global shortcut**: ⇧⌘Space on macOS, Ctrl+Alt+Space on Windows and Linux (X11), brings
  Oxbench to the front from any app.
- **Save the clipboard**: ⌃⌘V on macOS, Ctrl+Alt+V on Windows and Linux (X11), saves what you
  just copied to Saved Clips. Clips are kept in one AES-256-GCM encrypted file whose key lives
  in the system keychain (macOS Keychain, Windows Credential Manager, or the Secret Service on
  Linux), so they are never stored in plain text.
- **Menu bar icon** (system tray on Windows) with a menu to open any tool. Not on Linux.
- **Update check**: at launch, asks GitHub for the latest release and links to it when newer.
  Nothing is downloaded or installed automatically.

Each can be switched off from the gear menu at the top right.

## Packaging

Install the packager once with `cargo install cargo-packager --locked`, then:

```sh
cd crates/oxbench-app
cargo packager --release              # every format for this platform
cargo packager --release --formats dmg
```

Installers land in `target/packages/`. Its settings are in `[package.metadata.packager]` in
`crates/oxbench-app/Cargo.toml`.

| Platform | Formats |
|---|---|
| macOS | `.app`, `.dmg` |
| Windows | NSIS `-setup.exe` |
| Linux | `.deb`, `.AppImage` |

### Releases

1. Bump `version` in the root `Cargo.toml` and merge it into `master`, so the app's update check
   sees the new number.
2. Tag and push: `git tag v0.2.0 && git push origin v0.2.0`.
3. The `Release` workflow checks that the tag matches the version, runs fmt, clippy and the
   tests, then builds the installers: `.dmg` for Apple Silicon and Intel Macs, `-setup.exe` for
   Windows, `.deb` and `.AppImage` for Linux. It attaches them, a `SHA256SUMS` file and notes
   generated from the merged pull requests to a **draft** GitHub release.
4. Download an installer from the draft, try it, edit the notes, then publish.

Running the workflow by hand (Actions → Release → Run workflow) builds the same files as run
artifacts without making a release, which is a good dry run.

### macOS signing and notarisation

Builds are **ad-hoc signed** (`signing-identity = "-"`). They run on the Mac that built them;
on other Macs, Gatekeeper blocks the first launch until it is allowed in
System Settings → Privacy & Security (or with `xattr -dr com.apple.quarantine Oxbench.app`).

To sign and notarise for every Mac, with an Apple Developer ID:

- **Locally**: set `signing-identity` to the certificate's name, such as
  `"Developer ID Application: Your Name (TEAMID)"`, and export `APPLE_ID`,
  `APPLE_PASSWORD` (an app-specific password) and `APPLE_TEAM_ID` before running the packager.
- **In CI**: add the repository secrets `APPLE_SIGNING_IDENTITY`, `APPLE_CERTIFICATE`
  (base64 of the exported `.p12`), `APPLE_CERTIFICATE_PASSWORD`, `APPLE_ID`, `APPLE_PASSWORD`
  and `APPLE_TEAM_ID`. The release workflow uses them when they are present.

## Add a tool

1. Logic and tests in `crates/oxbench-app/src/backend/<tool>.rs`
2. UI in `crates/oxbench-app/src/panels/<tool>/mod.rs`
3. One entry in `crates/oxbench-app/src/panels/registry.rs`
4. A line drawing in `crates/oxbench-app/src/style/motifs.rs`, sketched on a 100-unit square

The compiler points out each place that still needs the new tool.

## Credits

Bundled fonts in `assets/fonts/`, each with its licence file:

- [Inter](https://rsms.me/inter/) (SIL Open Font License 1.1)
- [JetBrains Mono](https://www.jetbrains.com/lp/mono/) (SIL Open Font License 1.1)
- [Space Grotesk](https://github.com/floriankarsten/space-grotesk) (SIL Open Font License 1.1)
- [Phosphor Icons](https://phosphoricons.com/) (MIT)

egui also bundles [Noto Emoji](https://github.com/googlefonts/noto-emoji) (SIL Open Font License
1.1) and [emoji-icon-font](https://github.com/jslegers/emoji-icon-font) (MIT), so emoji in
Markdown and other text draw.

The app and menu bar icons in `assets/icons/` are the Oxbench mark (a ring over a bar), the
same shapes `crates/oxbench-app/src/components/logo.rs` draws in the app.
