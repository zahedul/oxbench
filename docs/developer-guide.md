# Oxbench developer guide

How Oxbench is put together, how to work on it, and the conventions the code follows. For using
the app, see the [user guide](user-guide.md).

- [Setup](#setup)
- [Repository layout](#repository-layout)
- [How the app runs](#how-the-app-runs)
- [Adding a tool](#adding-a-tool)
- [Styling](#styling)
- [Background work](#background-work)
- [Saved Clips storage](#saved-clips-storage)
- [Vault storage](#vault-storage)
- [Testing](#testing)
- [Code conventions](#code-conventions)
- [CI and releases](#ci-and-releases)

## Setup

You need a stable Rust toolchain (edition 2024). On Linux, also install the GTK and X11
development packages that `tray-icon` and `global-hotkey` need. The CI
workflow in `.github/workflows/` lists the exact `apt` packages.

```sh
cargo run -p oxbench-app                     # run the app
cargo test --all                             # all tests
cargo clippy --all-targets -- -D warnings    # lint; warnings fail CI
cargo fmt --all                              # format
```

Dependencies are built with `opt-level = 3` even in debug builds, because RSA key generation and
bcrypt are otherwise slow enough to stall tests.

## Repository layout

```
crates/oxbench-app/          The whole app (binary `oxbench`).
  src/
    main.rs                  Window setup and launch.
    app.rs                   OxbenchApp: frame loop, shortcuts, applying actions.
    app/ui_tests.rs          Whole-app UI tests and screenshot rendering.
    components/              Reusable UI.
      top_bar.rs             The page header: tool name, favorite, theme and settings buttons.
      sidebar.rs             Navigation: search, favorites, tools by category.
      command_palette.rs     ⌘K search over every tool.
      settings_menu.rs       The settings popover.
      actions.rs             AppAction: what the user did, applied by OxbenchApp.
      card.rs, pill.rs, …    Widgets every panel is built from.
    panels/                  The screens.
      home.rs                The home screen.
      <tool>/                One folder per tool: mod.rs (UI), tests.rs, and helper views.
      registry.rs            ToolId, categories, names, summaries, search keywords.
      tool.rs                The Tool trait.
    backend/                 Everything that isn't drawing.
      <tool logic>.rs        Parsing, hashing, diffing… for each tool, with unit tests.
      settings.rs            User settings; saved.
      workspace.rs           Active tool, favorites, recents, folded sections; saved.
      tasks.rs               JobSlot for background work.
      save_file.rs           Writing files, owner-only when private.
      update_check.rs        The GitHub release check.
      desktop/               Global shortcut and the menu bar / tray icon.
    style/                   Palette, fonts, icons, theme, visuals, backdrop and page artwork.
assets/
  fonts/                     Inter, JetBrains Mono, Space Grotesk, Phosphor icons.
  icons/                     App and tray icons.
```

`backend/` never draws: anything that parses, computes or formats belongs there, with its tests,
and `panels/` only lays it out. Its tool logic must not panic outside tests
(`unwrap`, `expect` and `panic!` are denied there).

## How the app runs

`OxbenchApp::ui` runs once a frame:

1. It polls the update check and desktop events, and reads keyboard shortcuts.
2. It paints the canvas, then the sidebar (`components::sidebar`) and the central panel. The
   central panel paints the page artwork, the top bar (`components::top_bar`), and either the
   home panel (`panels::home`) or the active tool.
3. UI code never changes app state directly. It pushes `AppAction`s (open a tool, toggle a
   favorite, open the palette, change a setting), and `apply_action` applies them after the
   frame is drawn.

Each tool is created on first open (`panels::create_tool`) and kept in a `HashMap<ToolId, Box<dyn
Tool>>`, so its inputs survive switching tools. `Workspace` and `Settings` are saved with eframe
storage (`app.ron`); tool inputs are not.

## Adding a tool

1. **Logic** in `backend/<tool>.rs`, declared in `backend/mod.rs`, with unit tests beside
   it. Return `Result<_, CoreError>` with messages a user can act on.
2. **Registry** (`panels/registry.rs`): add a `ToolId` variant, put it in `ToolId::ALL` (this order is the sidebar
   order within a category), and describe it in `ToolId::meta`: name, a short monospace
   `glyph` such as `JWT`, category, one-line summary, and search keywords.
3. **UI** in `panels/<tool>/mod.rs`: a struct that implements `Tool`, and a `create_tool` arm
   in `panels/mod.rs`.
4. **Artwork**: a `sketch_*` function and a match arm in `style/motifs.rs`. Motifs are drawn on a
   100-unit square with the `Sketch` helpers (`line`, `closed`, `circle`, `dot`, `rect`, `arc`).
   The motif test checks that every drawing stays inside its frame.
5. **Tests** in `panels/<tool>/tests.rs` using `egui_kittest`, and a screenshot entry in
   `app/ui_tests.rs` if the tool has a distinctive layout.

The matches on `ToolId` are exhaustive, so the compiler lists every place a new tool still needs.

Build tool pages from the shared components (`panel_card`, `input_row`, `copy_rows`, `view_tabs`,
`status`) so they match the rest of the app.

## Styling

- **Colours** come from `style::palette::Palette`. Read them with `Palette::of(ui)`, never
  hard-code a colour in a widget. Light is warm paper with a green accent; dark is near-black
  with an orange accent.
- **Fonts** are in `style::fonts`: `text_font`/`text_family` (Inter), `mono_font` (JetBrains
  Mono), `grotesk_family` (Space Grotesk, dark-theme headings) and `icon_font` (Phosphor).
  Icon code points are in `style::icons`; add only the ones you use, since unused constants fail
  the lint.
- **Glyphs**: the bundled fonts don't cover every Unicode symbol, and a missing glyph panics in
  tests. ↑ ↓ ⌘ ⇧ are safe; ↵ and ⏎ are not, so write "enter".
- **Shapes egui lacks**, such as radial glows, gradient rectangles, dashed outlines and
  round-capped lines, are in `style::paint`.
- **Narrow windows**: the widths where layouts fold (icon-only sidebar, one-pane vault, stacked
  columns) are constants in `style::layout`; use them rather than new numbers.
- **Scroll bars** are styled once in `style::visuals` (thin at rest, wider on hover, accent
  while dragged). egui's own edge fade is invisible on the glass cards, so long lists call
  `style::paint_edge_fades` with their card colour after the `ScrollArea`.
- **Page artwork**: `style::page_art` paints the tool's motif large in the bottom-right corner
  and two waves along the bottom; `paint_card_art` draws the motif small on Home cards.

## Background work

Anything that can take more than a frame, such as bcrypt, hashing a file, RSA key generation or a
large diff, runs on a thread through `tasks::JobSlot<T>`:

```rust
// When the input changes: spawn the work; the window repaints when it finishes.
self.job.start(ui.ctx(), move || expensive(input));

// Every frame: pick up a finished result, then draw from the slot.
self.job.poll();
match &self.job {
    JobSlot::Idle => {}
    JobSlot::Running(_) => { /* spinner */ }
    JobSlot::Finished(result) => { /* show it */ }
    JobSlot::Lost => { /* the worker stopped; show an error */ }
}
```

Starting a new job replaces the old one, and the old result is dropped when it arrives. Show the
previous result with a spinner while a new one runs.

## Saved Clips storage

`panels/saved_clips/` keeps clips in `saved-clips.json` in the eframe storage folder:

- `clip_file.rs` (`ClipFile`): the JSON list of clips, unencrypted by design. Every save
  writes a temporary file owner-only (0600), then renames it over the old file.
- `vault.rs`: the `ClipVault` trait and a worker thread, so file access never blocks the UI.
  Tests use `MemoryVault`.
- **Move to Vault** goes through `panels/handoff.rs`: Saved Clips queues a `ClipForVault` in the
  egui context and asks the app to open the Vault. The Vault opens it as a new secure note once
  unlocked. Only after the vault file is written does it report the clip as moved, and Saved
  Clips deletes it from `Tool::background`, which runs every frame even when the tool isn't
  shown.

Oxbench uses no system keychain. Secrets that need encryption belong in the Vault, so don't add
encryption back here. The old encrypted `saved-clips.vault` from earlier versions is not read or
deleted. If the file can't be read (damaged JSON), loading reports it and saving is refused, so
a bad file is never overwritten. Never log clip contents.

## Vault storage

`backend/vault/` holds the format; `panels/vault/` holds the screens.

- `sealed.rs`: `vault.oxv` is `OXVAULT\0`, a version byte, the Argon2id cost, then two key slots
  (password and recovery key). Each slot is a salt, a nonce and the 32-byte data key wrapped with
  AES-256-GCM under a key derived with Argon2id. The contents follow: a nonce and the AES-256-GCM
  ciphertext of the JSON item list, with the whole header as associated data, so editing any
  header byte makes the file fail to open. Costs outside sane limits are refused before any
  memory is allocated.
- `recovery.rs`: the recovery key is 24 characters from a 32-symbol alphabet without 0, 1, I
  or O (120 bits), shown in six groups of four.
- `entries.rs` also holds `VaultSettings` (auto-lock on or off, and after how many minutes),
  kept inside the encrypted file. New settings and entry flags such as `is_favorite` take a
  `#[serde(default)]`, so vaults saved before them still open.
- `store.rs`: writes `vault.oxv.tmp` owner-only, keeps the old file as `vault.oxv.bak`, then
  renames the new file into place.
- `entries.rs`: item types, fields, search (secret values are never searched) and reuse counts.
  `EntryKind::template` lists each type's fields. Items store fields by label, so a label never
  changes once released: to show different text, give the form cell a caption with
  `Cell::titled` in `panels/vault/editor.rs`. Add new fields at the end of a template.
- Custom fields carry a `FieldKind` (text, secret, URL, email, date, note); older items without
  one read as text, or secret when marked secret. Their rows are in `panels/vault/custom_fields.rs`.
- An SSH key's public key and type are read from its OpenSSH private key with
  `backend::keypair::read_openssh_public`; the public half is stored unencrypted in that format,
  so no passphrase is needed.

Auto-lock measures idle time with `idle::IdleClock`, the longer of a monotonic clock and the
wall clock, because the monotonic clock stops while macOS sleeps. A wall-clock jump of 30 seconds
or more beyond it means the computer slept, which locks the vault. Idle time is checked before a
frame's input counts as use, so the first mouse move after the limit can't keep the vault open.

Key derivation runs on a `JobSlot`, so unlocking never blocks the UI. Keys and decrypted
contents are zeroized when dropped. Never log item contents.

**Memory limit.** egui keeps the text of a `TextEdit` in its own buffers, and its galley
caches keep laid-out text, so a typed password can stay in memory after the vault locks until
that memory is reused. Zeroizing the vault's own data doesn't reach those copies. The user
guide states this limit; don't promise more in the UI. Tests use a tiny Argon2 cost and a
temporary folder (`vault_folder()` never returns the real data folder under `cfg(test)`).

## Testing

- **Core**: ordinary unit tests next to the code.
- **UI**: `egui_kittest` harnesses. Find nodes by accessible label (`get_by_label`), or by role
  and label (`get_by_role_and_label`) when two nodes share a label. Long-running work is awaited
  with `tasks::step_until`.
- **Sample credentials**: take passwords and keys for tests from `test_support`
  (`strong_password`, `plain_password`, `sample_access_secret`) rather than writing them as
  literals. Secret scanners such as GitGuardian flag random-looking strings next to words like
  "password", even in tests.
- **Screenshots**: render every page in both themes for a visual check:

  ```sh
  OXBENCH_SCREENSHOT_DIR=/tmp/shots cargo test -p oxbench-app render_screenshots -- --ignored
  ```

  Each page is rendered at 1280×820. The test is `#[ignore]`d, so normal test runs skip it.
  `render_responsive_screenshots` renders narrower windows the same way. Both write a sample
  vault to the same temporary folder, so run them together with `render_ -- --ignored
  --test-threads=1`. The sample items fill fields in template order.

## Code conventions

- `unsafe_code` is forbidden. Clippy `pedantic` is on, and warnings fail CI. Use
  `#[allow(..., reason = "...")]` only with a reason.
- Names explain themselves: functions start with a verb (`show_`, `paint_`, `find_`), and
  booleans with `is_`, `has_`, `can_` or `should_`.
- Comments explain *why*: a constraint, a workaround or a surprise. Don't narrate what the code
  does.
- Prefer early returns to nested `if`/`else`. Keep functions short and focused on one job.
- Errors are shown to the user in plain language. Never swallow them silently.
- Private data (keys, passwords, clips) is written owner-only through `save_file`, and is never
  logged or sent anywhere.

## CI and releases

- **CI** (`.github/workflows/ci.yml`) runs fmt, clippy and tests on macOS, Windows and Ubuntu for
  pull requests and pushes to `master`.
- **Releases** (`.github/workflows/release.yml`): bump `version` in the root `Cargo.toml`, then
  push a tag such as `v0.2.0`. The `verify` job checks the tag matches the version and runs fmt,
  clippy and tests; `package` builds with `cargo packager` on Apple Silicon and Intel macOS,
  Windows and Linux; `publish` writes `SHA256SUMS` and attaches everything to a draft release
  with generated notes. See the README for the steps and for macOS signing and notarisation.
- **AppImage**: `cargo-packager` 0.11.8 saves its `AppRun` without execute permission for
  others, which current `appimagetool` rejects. The workflow caches an executable copy first,
  and builds the AppImage in its own step so a failure there can't stop the `.deb`.
