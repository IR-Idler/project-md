# Project MD

A super lightweight Kanban board for one-person teams. Every board is a plain
Markdown file, so your boards work on any device and in any editor.

**Website:** https://ir-idler.github.io/project-md/

## Download

| Platform | |
| --- | --- |
| **macOS** (Apple silicon & Intel) | [Download Project-MD-macOS.dmg](https://github.com/IR-Idler/project-md/releases/latest/download/Project-MD-macOS.dmg) · [all releases](https://github.com/IR-Idler/project-md/releases) |
| **iPhone & iPad** | [Join the TestFlight beta](https://testflight.apple.com/join/BHt86z9U) |
| **Windows** | Coming later |

**Install on a Mac:** open the `.dmg` and drag Project MD to Applications. The app
is signed and notarized by Apple, so it opens without a warning.

## Board format

```
## List name            -> a column
### Card title 🟩       -> a card (optional color: 🟥 🟧 🟨 🟩 🟦 🟪)
Text below the card     -> the card's notes
### Card title ❗❗ 🟩    -> urgency 1-3 (❗ to ❗❗❗), before the color
- [ ] item / - [x] item -> checklist items inside a card
```

## Use

**Cards**
- Click a card to select it · double-click / Enter to open it · Esc closes
- Space (or the › arrow) expands a card to show its notes on the board; ⌥ does the whole list
- `1`–`6` set the color, `0` (or the same number again) removes it
- `⌥1`–`⌥3` or `⇧1`–`⇧3` set the urgency (`!`, `!!`, `!!!`), `⌥0` removes it. `⌃1`–`⌃3` work too,
  unless macOS uses them for switching desktops (System Settings → Keyboard →
  Keyboard Shortcuts → Mission Control)
- Checklists: in a card press ⌘L or "☐ Checklist"; Enter adds the next item. Tick items on the expanded card
- Notes show **bold**, *italic*, `code`, bullets and clickable links
- `N` adds a card to the selected card's list (or the first list)
- Arrow keys move the selection, ⌥ + arrows move the card
- Backspace deletes the selected card · ⌘Z / ⇧⌘Z undo / redo

**Lists**
- Drag cards between lists, drag list headers to reorder, double-click a header to rename
- The header shows the card count; hover it for "sort by urgency" and delete, › hides the cards

**Board folders**
- On first launch the app asks where your boards live, like an Obsidian vault:
  create a folder in **iCloud** (same boards on iPhone and Mac) or on this device,
  or choose any existing folder (Files on iPhone, Finder on Mac)
- A folder in iCloud is the app's own folder, "iCloud Drive › Project MD", in
  Files and Finder. The GitHub Mac app finds it once the iPhone app has made it;
  before that it can use any folder in iCloud Drive with "Choose existing folder…"
- New boards go straight into the open folder (only the name is asked), and the
  + menu (Mac) or the board menu (iPhone) lists every board in it
- Switch folders with ⇧⌘O, File › Board Folders…, the + / board menu or Settings › Board folder
- iPhone: long press a board in the board menu; Mac: right-click its tab.
  Then **Rename** or **Delete**
  (moves it to the Trash on a Mac, to Recently Deleted in Files on iPhone)
- Long press (Mac: right-click) a folder in Board Folders: **Rename** or **Remove from Board Folders**
  (only takes it off the list; the folder and its boards stay where they are,
  and choosing the folder again brings it back)
- "Open file…" still opens single files from anywhere

**Board**
- ⌘F search (matches are highlighted) · Filter button: by color and urgency
- ⌘+ / ⌘− / ⌘0 zoom · ⌘O open files · ⌘N new board · ⌘W close tab · ⌘1–9 switch tabs
- Drag tabs to reorder them
- ⌘, (on the Mac also Project MD › Settings… in the menu bar; on iPad the gear button; on iPhone the board menu) opens Settings (light / dark / system appearance)
- The Mac app checks GitHub Releases once a day and offers new versions (Project MD → Check for Updates… checks now)
- Drop `.md` files on the window, or use Finder's "Open With → Project MD"

Changes are saved to the file immediately; edits made in other apps (or synced
in by iCloud / Google Drive) show up live, also while a card is open.

## Develop

```bash
npm install
npm run tauri dev      # run the app with live reload
npm run tauri build    # build src-tauri/target/release/bundle/macos/Project MD.app
```

Needs Node and Rust (`rustup`). Stack: Tauri 2 (Rust) + TypeScript/Vite, no framework.

## Release

Bump `version` in `src-tauri/tauri.conf.json` and `package.json`, then push a tag:

```bash
git tag v0.2.0 && git push origin v0.2.0
```

GitHub Actions ([release.yml](.github/workflows/release.yml)) builds a universal
macOS `.dmg` and attaches it to the release as `Project-MD-macOS.dmg`.
The website lives in [`docs/`](docs/) and is served by GitHub Pages from `main`.

## Mac App Store

The Mac App Store version is the same app built with the `app-store` feature
and [`tauri.appstore.conf.json`](src-tauri/tauri.appstore.conf.json). It differs
from the GitHub download in two ways:

- It runs in Apple's sandbox ([entitlements](src-tauri/appstore/Entitlements.plist)).
  It can only open boards the user picked, dropped on the window or opened from
  Finder, and keeps a security-scoped bookmark for each so they reopen after a relaunch.
- It has no GitHub update check (no menu item, no Settings row): the App Store updates it.

**One-time setup** at developer.apple.com and App Store Connect:

1. Certificates → create **Apple Distribution** and **Mac Installer Distribution**,
   download both and double-click them to add them to the keychain.
2. Identifiers → `com.projectmd.board` (already exists for iOS) → make sure macOS is allowed
   and **iCloud** (container `iCloud.com.projectmd.board`) is on. The iPhone setup in Xcode
   already turned it on.
3. Profiles → new **Mac App Store Connect** profile for `com.projectmd.board` with the
   Apple Distribution certificate. Save it as `src-tauri/appstore/embedded.provisionprofile`
   (git ignores it). Make it **after** iCloud is on, so the profile includes it; without
   iCloud in the profile the app won't start.
4. In App Store Connect → Project MD → **Pricing and Availability**, turn off
   "iPhone and iPad Apps on Apple Silicon Macs", so Mac users get the real Mac app.
5. App Store Connect → Project MD → add the **macOS** platform. The Mac version
   shares the iPhone app's listing; it needs its own Mac screenshots (e.g. 2880×1800).

**Each release:**

```bash
scripts/build-mac-app-store.sh 1
```

The number is the build number and must go up with every upload. The script
prints the path of a signed `.pkg`: drag it into Apple's Transporter app to
upload, then pick the build in App Store Connect and submit it for review.
