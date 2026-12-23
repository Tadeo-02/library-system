# library-system

A small desktop app to run a bookstore or comic shop counter: sell, keep the catalog and stock, change many
prices at once, and see the day's sales. It works offline and runs well on an old PC. Two PCs can later share
one database on the internet (see [the plan](docs/arquitectura-2-pcs.md)).

It was built for one shop in Argentina, so the app is in Spanish and prices are in pesos.

> **Today it can:** sell (with a barcode scanner), keep the catalog and stock, sell merch, change prices in bulk,
> show daily sales, undo mistakes and make backups. The plan lives in Trailhead, project "Library-Manager".

## Keys

Everything has a key, so the clerk rarely needs the mouse.

| Key   | Screen                       |
| ----- | ---------------------------- |
| `F1`  | Vender: the sale screen      |
| `F2`  | Catálogo: products and stock |
| `F3`  | Precios: change many prices  |
| `F4`  | Ventas: the day's sales      |
| `F5`  | Copias: backups              |
| `F6`  | Historial: undo              |
| `F7`  | Conexión: online mode        |
| `F8`  | Reportes: sales by month     |
| `F12` | Completar venta              |

A barcode scanner works like a keyboard: on Vender, scan and the item goes in the cart.

## Stack

- [Tauri 2](https://v2.tauri.app) (Rust) app window, using the system web view. Small binary (~5 MB).
- [SvelteKit](https://svelte.dev/docs/kit) (Svelte 5, TypeScript) as a static SPA (`adapter-static`).
- SQLite through [`rusqlite`](https://docs.rs/rusqlite) (bundled SQLite), WAL mode.
- Vitest, `cargo test`, ESLint + Prettier, `svelte-check`, clippy, GitHub Actions + SonarCloud.

## Getting started

Needs Node 22+, Rust (stable, via [rustup](https://rustup.rs)) and the Tauri system libraries.

### Fedora (43)

```sh
sudo dnf install webkit2gtk4.1-devel openssl-devel curl wget file libappindicator-gtk3-devel librsvg2-devel libxdo-devel
sudo dnf group install c-development
sudo dnf install nodejs22 # or use mise/nvm
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
```

### Arch Linux (CachyOS, Omarchy)

```sh
sudo pacman -S --needed webkit2gtk-4.1 base-devel curl wget file openssl appmenu-gtk-module libappindicator-gtk3 librsvg xdotool nodejs-lts-jod npm rustup
rustup default stable
```

### Windows

Install [WebView2](https://developer.microsoft.com/microsoft-edge/webview2) (preinstalled on Windows 10/11),
the Visual Studio C++ build tools, Node 22 and rustup. See the [Tauri prerequisites](https://v2.tauri.app/start/prerequisites/).

### Run

```sh
npm install
npm run app          # dev window with hot reload
npm run app:build    # release build + installers (deb, rpm, AppImage / NSIS on Windows)
```

The database is created on first start at `~/.local/share/com.tadeo.librarysystem/library.db`
(Linux) or `%APPDATA%\com.tadeo.librarysystem\library.db` (Windows).

## Desktop app

Install it once, then open it from its shortcut, with no terminal:

```sh
npm install
npm run desktop:install
```

On Windows this is only for development. The shop's PC gets the installer, see below.

This builds the release version (a few minutes the first time) and adds:

|          | Linux                                                                           | Windows                                 |
| -------- | ------------------------------------------------------------------------------- | --------------------------------------- |
| Program  | `~/.local/share/library-system/bin/`                                            | `%LOCALAPPDATA%\Programs\LibrarySystem` |
| Shortcut | App menu (`~/.local/share/applications/library-system.desktop`) and the desktop | Start Menu                              |

The installed app uses the same database as `npm run app`. The Windows part has not been tested yet.

- **GNOME** (Fedora, CachyOS) shows icons on the desktop only with an extension such as Desktop Icons NG. The app
  menu entry always works. If the desktop icon doesn't start, right-click it and choose _Allow Launching_.
- `npm run update` gets the newest version: it pulls `main`, installs packages, backs up the database to `backups/`
  in the data folder, rebuilds and refreshes the shortcut. It needs the app closed and a clean
  checkout on `main`.
- `npm run desktop:uninstall` removes the program and shortcuts. Your data stays.

### Windows installer

The `Windows` workflow builds it on GitHub, so the shop's PC needs no build tools. Each run tests that it installs,
starts, updates and uninstalls, and keeps it as the `windows-installer` artifact.

To publish a version: change `version` in `src-tauri/Cargo.toml` (the only place), run `cargo check` to update
`Cargo.lock`, merge, then push a tag with that version, such as `v0.2.0`. The installer ends up in a draft release.

[docs/instalar-windows.md](docs/instalar-windows.md) (in Spanish) is the guide for the shop.

## Backups

The app makes a backup when it starts and every two hours while something changes, in `backups/` in the data folder. The Copias screen (`F5`)
makes one at any time, restores one, and can copy each new backup to a second folder such as a USB drive.

- Each folder keeps the newest 14, plus the newest one of each of the last 14 days that have any. The screen can
  change that number; `npm run update` follows it too.
- The app also makes one before a new version changes the database.
- Restoring only takes backups made by this app, and backs up the current data first. Backups from older versions of the app are brought up to date.
- Exportar planillas writes products, sales, returns, stock and prices as CSV files for a spreadsheet.
- [docs/continuidad.md](docs/continuidad.md) (in Spanish, for the shop) has the daily routine and what to do if the PC
  breaks.
- To move to another computer, pick the USB folder there: its backups show up in the list.

## Scripts

| Script                      | What it does                            |
| --------------------------- | --------------------------------------- |
| `npm run app`               | Start the desktop app in dev mode       |
| `npm run app:build`         | Release build and installers            |
| `npm run desktop:install`   | Build, install and add the shortcut     |
| `npm run desktop:uninstall` | Remove the app, keep the data           |
| `npm run update`            | Update the installed app from `main`    |
| `npm run lint`              | Prettier check + ESLint                 |
| `npm run check`             | Type check Svelte and TypeScript        |
| `npm test`                  | Frontend unit tests (Vitest)            |
| `npm run format`            | Format frontend code                    |
| `cargo test`                | Backend tests (run inside `src-tauri/`) |

## Layout

- `src/` — UI (SvelteKit). `src/lib/api.ts` is the typed bridge to the Rust commands.
- `src-tauri/db/` — the `library-db` crate: data access and business rules, shared with the server.
  Each function takes a `&Connection` so tests use an in-memory DB. The app re-exports it as `db`.
- `src-tauri/src/backup.rs` — database backups. Shares its folder and file names with `desktop/backup.js`.
- `src-tauri/db/src/handle.rs` — `handle(name, args)`, the one entry point for the shop's data. The UI reaches it
  through the `call` command in `src-tauri/src/commands.rs`, which also has the backup and export commands.
- `src-tauri/server/` — `library-server`, the server of online mode (decision 0009). Not in use yet. Run
  `cargo run -p library-server` inside `src-tauri/` to see its commands.
- `desktop/` — install, update and uninstall scripts for the desktop shortcut.
- `src-tauri/db/migrations/` — SQL migrations, applied in order using `PRAGMA user_version`.

## How the data stays honest

A few ideas keep the numbers trustworthy:

- **Money is counted in whole cents**, so totals never drift.
- **Stock is a list of movements** (sale, purchase, loss…), so you can always see why the count is what it is.
- **Nothing is erased.** Undoing a mistake adds the opposite change, and a voided sale stays in the history.
- **Every price change is kept**, and a bulk change can be undone as a whole.

The full, strict rules are in the wiki: start at [docs/index.md](docs/index.md). Plans: [merch](docs/merch.md), still
waiting on answers from the shop, [two PCs online](docs/arquitectura-2-pcs.md), and the
[questions for the shop](docs/preguntas-local.md) (in Spanish).
