# Standards

## Must always hold

- The app must stay fast on low-end PCs: no heavy UI libraries, no animations, no big fonts or images.
- The UI is flat: no rounded corners, no shadows. The full design pass is done with the owner, not alone.
- The counter comes first: a change that slows a sale or makes the clerk reach for the mouse needs the owner's OK.
- Money is integer cents everywhere (Rust `i64`, TS `number` of cents). Never floats, never pesos as decimals.
  Percentages are basis points (`1000` = 10 %).
- Stock changes only by inserting `stock_movements` rows. Never `UPDATE products SET stock_qty`.
- Nothing is deleted to undo: undo adds the opposite change, with `undoes` pointing at the first one.
- Text on screen is Spanish (Argentina). Code, comments and database codes are English. `src/lib/labels.ts` maps
  codes to Spanish names. Error messages are Spanish and say what to do next.
- The repo is public: never commit third-party catalog data. `seed/ovnipress-sample.json` stays local.

## Code

- The UI reaches the database only through `handle(name, args)` (`src-tauri/db/src/handle.rs`), which the `call`
  command runs. In online mode, `src-tauri/src/online.rs` decides where each command runs: reads (`READS` in
  `handle.rs`) on the PC's copy, sales into the queue, every other change on the server. A new read command goes
  in `READS`. `src/lib/api.ts` types each call. A new data command gets a branch in `handle` and a method in
  `api`. Backups, folder dialogs and exports belong to each PC: they stay their own Tauri commands.
- The shop's data and its rules live in the `library-db` crate (`src-tauri/db/`), which the server
  (`src-tauri/server/`) shares. Each of its functions takes a `&Connection`, so tests use an in-memory database.
  The server adds nothing to the shop's schema: its own tables start with `server_`.
- Business rules are checked in Rust, inside a transaction. The UI may check too, but the backend is the guard.
- A write that touches several rows is all or nothing: one transaction.
- Schema change = a new file in `src-tauri/db/migrations/` plus an entry in `MIGRATIONS` (`src-tauri/db/src/lib.rs`).
  Never edit a migration that has shipped.
- New business rule = a test that proves it, in the same change.

## Before pushing

Run all of these and fix what fails:

```sh
npm run lint && npm run check && npm test && npm run build
cd src-tauri && cargo fmt && cargo clippy --all-targets -- -D warnings && cargo test
```

## Version number

- It shows in the top left corner of the app. It lives in one place: `version` in `src-tauri/Cargo.toml`.
  The `version` in `package.json` is not used: leave it alone.
- `0.MINOR.PATCH`. Every PR that changes the app raises it: a `feat` adds 1 to MINOR and sets PATCH to 0; a `fix`
  or any other change to the app adds 1 to PATCH. PRs with only docs don't change it.
- It started at `0.20.0` on 2026-12-17: MINOR is the count of "New" changes in Trailhead's version history.
- `1.0.0` is for the day the shop starts using the app. The owner decides it.
- After changing it, run `cargo check` in `src-tauri` so `Cargo.lock` follows.
- The server only talks to PCs with its same version: once there is a server, update it and the PCs together.

## Git and GitHub

- Commits and PR titles use Conventional Commits: `feat(scope): …`, `fix: …`, `docs: …`, `chore: …`.
- Branches: `feat/…`, `fix/…`, `chore/…`, `docs/…`. Never "claude" in a branch name.
- No `Co-Authored-By: Claude`, `Claude-Session:` or "Generated with Claude Code" in commits, PR titles or PR
  bodies. Check for them and strip them before pushing, also from commits made in other sessions.
- The owner commits and pushes from their own shell. Push or open a PR only when the owner says so.
- Keep `~/Projects/library-system` up to date with the work, so the owner can test it there.

## Trailhead (project "Library-Manager")

Read `get_project_overview` first.

- **To-dos** are the task list. Check one off when its work is merged and verified.
- **Cards are a story map, not to-dos.** One column per activity (Catálogo, Venta, Precios…), made with
  `add_column`. One card per user story, in Spanish, in priority order:
  - `storyId`: `HU-01`. `update_card` and `move_card` accept it as the card.
  - `title`: short name of the story.
  - `notes`: `Como <rol>, quiero <acción>, para <beneficio>.`
  - `acceptanceCriteria`: a plain list. Trailhead numbers it AC-1, AC-2…
  - `status`: short note, e.g. `Hecho`, `En PR #4`, `Pendiente`.
  - `sideNote`: a caveat, link or open question.
- The column "Versiones" is not a story column: one card per version of the app (`v0.20.0`), with what it brings and
  its PRs. Add the card in the same work that raises the version.
- Stories never move to Done and are never ticked off: they stay in their column and `status` changes.
- If the tools lack these fields, the MCP server is older than Trailhead. Ask the owner to reconnect it. Never put
  story fields in `notes`.
- Client requests stay on their own card, in the client's original wording.
- New bugs or ideas go to to-dos, never straight into a story column.

## Talking to the owner

Short, plain sentences, in Spanish.
