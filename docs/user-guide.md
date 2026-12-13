# Oxbench user guide

Oxbench is a desktop toolkit for everyday developer chores: reading JSON, converting
timestamps, decoding tokens, making passwords and keys. Everything runs on your computer. No
tool sends your input anywhere; the only network request Oxbench ever makes is the optional
update check.

- [Getting around](#getting-around)
- [Keyboard shortcuts](#keyboard-shortcuts)
- [Settings](#settings)
- [The tools](#the-tools)
- [The Vault](#the-vault)
- [Saved Clips and your keychain](#saved-clips-and-your-keychain)
- [Where your data lives](#where-your-data-lives)
- [Troubleshooting](#troubleshooting)

## Getting around

**Sidebar.** Every tool, grouped into Data & network, Security and Generators. Click a group
title to fold it. Drag the sidebar's right edge to make it wider.

**Small windows.** In a narrow window the sidebar shows only icons; hover one to see its name.
The Vault folds to fit too: its type list becomes a dropdown, a very narrow window shows the
item list or one item's details at a time (**‹ All items** goes back), and side-by-side fields
stack.

**Home.** Shows your favorites and the tools you opened most recently. Click **Home** at the
top of the sidebar to come back to it.

**Favorites.** Click the star at the top right of any tool to pin it. Favorites appear at the
top of the sidebar and on Home, and the first nine open with ⌘1 to ⌘9. Click the star again to
unpin.

**Command palette.** Press ⌘K, or click **Search tools** in the sidebar, then type part of a
tool's name or what it does: "sha" finds the Hash Generator, "uuid" finds UUID / ULID. Use ↑ and
↓ to choose, Enter to open, Esc to close.

**Theme.** The half-filled circle at the top right switches between the light and dark themes.

Each tool keeps what you typed while you visit other tools, until you quit.

## Keyboard shortcuts

On Windows and Linux, read Ctrl for ⌘ and Alt for ⌥.

| Shortcut | Does |
|---|---|
| ⌘K | Open the command palette |
| ⌘1 to ⌘9 | Open favorite 1 to 9 |
| ⌥⌘↓ / ⌥⌘↑ | Next / previous tool, in sidebar order |
| ⌘E | Switch between Editor and Preview in the Markdown Previewer |
| ⌘O / ⌘S | Open / save a file in the Markdown Previewer |
| ⇧⌘Space | Bring Oxbench to the front from any app (Ctrl+Alt+Space elsewhere) |
| ⌃⌘V | Save the clipboard to Saved Clips from any app (Ctrl+Alt+V elsewhere) |

The last two are global: they work while another app is in front. On Linux they need X11.

## Settings

Open the gear at the top right.

- **Global shortcuts**: turns ⇧⌘Space and ⌃⌘V on or off.
- **Show in the menu bar** (**Show in the system tray** on Windows): an icon with a menu to
  open any tool. Not available on Linux.
- **Check for updates at launch**: asks GitHub for the latest release and shows a link when a
  newer one exists. Nothing downloads or installs on its own. **Check now** asks straight away.

## The tools

### Data & network

**JSON Viewer.** Paste JSON on the left. On the right, choose:
- **Format**: indented text, or **Minify** it, optionally with **Sort keys**.
- **Tree**: fold and unfold objects and arrays.
- **Query**: run a JSONPath expression such as `$.items[*].id`.
- **Schema**: check the input against a JSON Schema you paste.

Errors point to the line and column.

**Epoch Converter.** The current Unix time, live, at the top (Pause stops it). Then:
- **Convert**: timestamp → date and date → timestamp. The unit (seconds, milliseconds,
  microseconds or nanoseconds) is detected for you, or pick one. Choose any time zone.
- **Duration**: a number of seconds as days, hours and minutes.
- **Periods**: the first and last second of a day, month or year.

**Text Compare.** Paste two texts. The differences appear below, **Side by side** or
**Unified**, with changed words highlighted. You can ignore case or whitespace, **Swap** the two
sides, and **Copy patch** to copy a unified diff.

**Markdown Previewer.** Write or paste Markdown in **Editor**, read it in **Preview**, or see
both side by side in **Split** (⌘E switches between Editor and Preview). Opening a file or the
sample shows the preview straight away. The toolbar counts lines, words, tables and diagrams.
- The preview draws GitHub's tables, task lists, strikethrough and footnotes, coloured code
  blocks, and Mermaid `erDiagram` blocks as boxes and lines. Other Mermaid diagrams show their
  source.
- **Outline**: the document's sections. The one you are reading is highlighted, and its number
  shows above the preview. Click one to jump to it.
- **Open…** (⌘O) and **Save…** (⌘S) read and write `.md` files.
- **Copy HTML** copies the page as HTML. **Export** saves a standalone page, titled after the
  first `#` heading, that looks right in any browser.
- Links within the page, such as `[Install](#install)`, jump to that heading. Headings get
  GitHub's anchors, or the one you give with `## Install {#setup}`.
- Links to other Markdown files, such as `[Leave](leave.md#balance)`, open that file in the
  previewer. Other links open in your browser.
- Images aren't loaded, so nothing is fetched from the internet. The preview shows each image's
  description instead.

**IP / CIDR Calculator.** For IPv4 and IPv6:
- **Subnetting**: what a network such as `10.0.0.0/22` covers: mask, first and last host, size.
- **Split**: divide a network into smaller subnets.
- **Merge**: combine a list of networks into the fewest that cover them.

### Security

**JWT Decoder.** Paste a token to see its header, payload, claims and whether it has expired.
To verify the signature, give the secret (HS256, HS384, HS512) or the public key as PEM, JWK or
JWK Set (RS, PS, ES and EdDSA algorithms).

**Hash Generator.** Hash **Text** or a **File**. The digests are MD5, SHA-1, SHA-224, SHA-256,
SHA-384, SHA-512, SHA3-256, SHA3-384, SHA3-512 and BLAKE3. Turn on **HMAC with secret key** for
keyed hashes. Paste a published checksum into **Compare with a known hash** to check a download.

**Password Generator.** Passwords of any length from the character sets you pick, or
passphrases of random words. The meter estimates strength and time to crack. **Check a
password** rates one you already have. The history is cleared when you quit.

**Bcrypt.** Hash a password with the cost factor you choose, or check a password against an existing
bcrypt hash. Bcrypt is slow on purpose, so a high cost can take a few seconds.

**Key Pair Generator.** Ed25519, EC (P-256, P-384) or RSA (2048, 3072, 4096 bits) keys, as
OpenSSH or PEM, with an optional comment. Shows the private key, the public key and the SHA256
fingerprint. Copy each, or download it as a file that only you can read.

**Vault.** Logins, API keys, SSH keys, databases, cloud accounts, `.env` files, certificates,
Wi-Fi networks and secure notes, locked with a password only you know. See [below](#the-vault).

**Saved Clips.** Keeps things someone sent you, such as a password, a token or a link, so you
can find them later. See [below](#saved-clips-and-your-keychain).

### Generators

**UUID / ULID.** Generate UUIDs (versions 1, 3, 4, 5, 6 and 7, plus nil and max) or ULIDs, one
or many at a time. Paste an ID on the right to see its version and, for time-based ones, when
it was made.

**Random String.** Nano IDs, strings from your own alphabet, or random bytes as Hex, Base64 or
Base64URL.

**QR Generator.** Encode text or a link, or a **Wi-Fi** network (name, password and whether
it's hidden) that phones can join by scanning. Choose size, error correction, colours and
margin, then download a PNG or SVG, or copy it.

**Lorem Ipsum.** Placeholder paragraphs, sentences or words, as plain text or HTML, optionally
starting with "Lorem ipsum…".

## The Vault

**First use.** Creating the vault takes two steps:
1. **Password.** Choose a master password of at least 4 characters. The meter shows how hard it
   is to guess, and the checklist suggests how to make it stronger, but a weak password is
   allowed. Choose whether the vault locks itself (on by default), and tick that you understand
   there is no reset.
2. **Recovery key.** Oxbench shows a 24-character key, such as `K7QM-2VXP-9LDA-4HTR-8WNE-C3ZB`.
   It is the only way back in if you forget the password; nobody, Oxbench included, can reset
   it for you. Copy it into your password manager or save it as a file, then type its last 4
   characters to open the vault.

Nothing is saved until you type those 4 characters, so **Back** lets you change the password.

**Items.** Click **+ New item**. Pick a type on the left; the form on the right changes to that
type's fields, and anything you have already typed is kept. Fields marked *required* must be
filled before **Save to vault** (or ⌘S / Ctrl+S) works.

- Secret values, such as passwords and keys, stay hidden until you click the eye, and search
  never looks inside them. **Generate** makes a random 24-character password, and a bar shows how
  strong the password is.
- **Environment** marks an item Dev, Staging or Prod. Click the chosen one again to clear it.
- **Env files** list their variables as a key/value table. Values stay hidden until you click
  the eye; **Import .env** reads a file (a key already there takes the file's value),
  **Add variable** adds a row, and **Copy as .env** copies them all in the chosen **Format**.
- **API keys** have a service, key type, base URL, expiry date and scopes. **Paste** in the key
  box fills it from the clipboard. Type a scope and press Enter, a comma or a space.
- **SSH keys** keep the private key hidden except its first and last lines; click it or the eye
  to see and edit it, or **Import file** to load one. An OpenSSH private key fills in its key
  type and public key by itself, even when it has a passphrase.
- **Cloud accounts** keep the provider, account ID, region, console URL, IAM user, a password
  and an access key pair; only the account ID and secret access key are required.
- **Wi-Fi networks** show a QR code beside the fields as you type; a phone that scans it joins
  the network. They have no environment.
- **Secure notes** have a title and a Markdown note. The toolbar makes the selection bold,
  italic or code, or turns the selected lines into a bulleted or numbered list.
- Databases show a connection string built from the fields, with the password masked. Copying it
  copies the real password. SSH keys show the command to connect, such as
  `ssh deploy@bastion.example.com -p 2222`, ready to copy into a terminal.
- **Favorites**: click the star next to **Edit** on an item's page. Starred items are listed
  first, marked with a star, and **Favorites** in the types list shows only them.
- **Notes** take Markdown, and the item's page shows them formatted. Links open in your browser.
- **Tags** filter the list. Type a tag and press Enter, a comma or a space.
- **Custom fields** hold anything the type has no field for. Click **Add field** and choose
  Text, Secret, URL, Email, Date or Note, name it, fill it in and press Enter (Esc drops a new
  one). Saved fields fold into chips next to the heading; click one to edit it, and Enter
  folds it back. Drag the dots on the left to reorder. Two fields can't share a name: the
  second is flagged until you rename it. A revealed secret hides itself again after 10 seconds.

After you save, the item opens with a **New** badge, and a message at the bottom offers **Undo**
for a few seconds, which puts the item back as it was (or removes it, if it was new).

**Settings.** The gear next to **Lock now** opens the vault's settings:

- **Change master password** asks for the current password, then the new one twice. Your items
  are re-encrypted with the new password; your recovery key keeps working unless you also tick
  **Also create a new recovery key**.
- **Auto-lock** turns locking on or off, and sets how long the vault waits without use: 1, 5
  (the default), 15 or 30 minutes, or an hour. With it on, the vault also locks when the window
  loses focus.
- **Recovery key** makes a new key after asking for your password. The new key is shown once and
  only replaces the old one after you type back its last 4 characters; **Cancel** keeps the old
  password and key.
- **Backup and export** saves a copy of the vault file, still encrypted. It opens with the
  password and recovery key the vault had when you exported it.

**Copying.** When you copy a secret, Oxbench clears it from the clipboard after 30 seconds,
unless you have copied something else by then.

**Locking.** Click **Lock now** or press ⌘L. With auto-lock on, the vault also locks after the
time you chose (5 minutes unless you changed it) and as soon as you switch to another app. While it's locked, nothing in it
can be read, even by Oxbench.

**Forgot the password?** On the lock screen click **Use recovery key**, type the 24-character key
(any case, with or without dashes) and choose a new password.

**How it's kept.** The vault is one file, `vault.oxv`, encrypted with AES-256-GCM. The key comes
from your password through Argon2id (64 MiB, 3 passes), so guessing passwords is slow. Your
password and recovery key are never stored, and the vault never touches the network or the
system keychain. Each save keeps the previous file as `vault.oxv.bak`.

**A known limit.** Locking wipes the vault's keys and contents from memory. Text you type into
a field, though, is held by the window toolkit and may stay in memory until that memory is
reused. Nothing writes it to disk, but software that can read Oxbench's memory while it runs
could find it. Lock the vault and quit Oxbench on a computer you don't trust.

## Saved Clips and your keychain

Save a clip in either of two ways:
- Press ⌃⌘V in any app to save what's on your clipboard.
- Open Saved Clips and click **Save clipboard**, or paste into the box.

Oxbench guesses what each clip is (**URL**, **Secret** or **Text**) and suggests a label. You can
rename it. Clips that look like passwords or tokens are hidden until you click **Show**, and
you can hide any clip with **Hide as secret**. **Search** finds clips by label, and by content
for clips that aren't hidden.

**How clips are kept.** All clips live in one file encrypted with AES-256-GCM. The encryption
key is stored in your system keychain: macOS Keychain, Windows Credential Manager, or the
Secret Service (GNOME Keyring, KWallet) on Linux. Clips are never written in plain text and
never leave your computer.

**The keychain prompt (macOS).** The first time Oxbench reads its key, macOS may ask for your
login password. Choose **Always Allow** so it doesn't ask every time. If you choose Deny,
Saved Clips can't open until you allow it.

## Where your data lives

| What | Where |
|---|---|
| Favorites, recent tools, settings, theme | `app.ron` in Oxbench's data folder |
| Saved clips (encrypted) | `saved-clips.vault` in the same folder |
| The clips' key | Your system keychain, under "Oxbench Saved Clips" |
| Vault (encrypted) | `vault.oxv`, and the previous save as `vault.oxv.bak`, in the same folder |

The data folder is `~/Library/Application Support/Oxbench` on macOS,
`%APPDATA%\Oxbench\data` on Windows and `~/.local/share/oxbench` on Linux.

To start over, quit Oxbench and delete that folder. If you delete the folder, also delete the
"Oxbench Saved Clips" keychain entry. If you delete only the keychain entry, the clips file
can't be read any more. Deleting the folder also deletes the vault: keep a copy of
`vault.oxv` if you want to keep it.

## Troubleshooting

**macOS says Oxbench can't be opened.** Builds that aren't notarised are blocked the first
time. Open System Settings → Privacy & Security and click **Open Anyway**.

**The keychain keeps asking for my password.** Choose **Always Allow**, not **Allow**.
Development builds change their signature each time they're rebuilt, so macOS asks once again
after every rebuild.

**A global shortcut does nothing.** Check that **Global shortcuts** is on in Settings. Another
app may already use the same keys. On Linux under Wayland, global shortcuts aren't available.
