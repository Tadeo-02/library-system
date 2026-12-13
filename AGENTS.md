# Working on library-system

## Project management

This repo is tracked in Trailhead as the project "Library-Manager" (use the `trailhead`
MCP tools). Before starting, read `get_project_overview`. When you pick up a card,
move it to "In progress"; when done, move it to Done (or complete the to-do)
and comment on the related message or answer today's check-in with what changed.
New bugs or ideas go to the card table's Triage.

## Rules

- Must stay fast on low-end PCs: no heavy UI libraries, no animations, no big fonts or images.
- UI is flat: no rounded corners, no shadows. The full design pass is done together with the owner.
- Money is integer cents. Stock changes only via `stock_movements`. See README "Data rules".
- New schema change = new file in `src-tauri/migrations/` and an entry in `MIGRATIONS` (`src-tauri/src/db/mod.rs`).
- Before pushing: `npm run lint`, `npm run check`, `npm test`, `npm run build`, and in `src-tauri/`:
  `cargo fmt`, `cargo clippy --all-targets -- -D warnings`, `cargo test`.
- Commits and PR titles use Conventional Commits (`feat(scope): …`, `fix: …`, `docs: …`, `chore: …`).
