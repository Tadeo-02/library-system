# Working on library-system

## Project management (Trailhead)

Tracked in Trailhead as "Library-Manager". Use the `trailhead` MCP tools; read `get_project_overview` first.

- **To-dos** are the task list. Check them off when the work is merged and verified.
- **Cards are a story map, not to-dos.** One column per activity or function (e.g. Catalog, Sale, Prices,
  Sales). Each card is a user story:
  - Title: `HU-xx · <short name>`
  - Body: `Como <rol>, quiero <acción>, para <beneficio>.`, then acceptance criteria `AC-1: …`, `AC-2: …`
  - A short status note and a side note.
- Don't tick cards off like tasks. Don't add, move or restructure cards until Trailhead supports this format
  (the owner is extending it).
- Client requests stay on their own card, in the client's original wording.
- New bugs or ideas go to to-dos, never straight into a story column.

## Git and GitHub

- No `Co-Authored-By: Claude`, `Claude-Session:` or "Generated with Claude Code" lines in commits, PR titles or
  PR bodies. Check for them and strip them before pushing, also from commits made in other Claude sessions.
- Commits and pushes are made from the owner's own shell, with the owner's git identity.
- Branch names never contain "claude". Use `feat/…`, `fix/…`, `chore/…`, `docs/…`.
- Push or open a PR only when the owner says so.
- Keep `~/Projects/library-system` up to date with the work, so the owner can test it there.

## Working style

- Talk to the owner in short, plain "caveman" sentences.
- The repo is public: don't commit third-party catalog data (`seed/ovnipress-sample.json` stays local).

## Rules

- Must stay fast on low-end PCs: no heavy UI libraries, no animations, no big fonts or images.
- UI is flat: no rounded corners, no shadows. The full design pass is done together with the owner.
- Money is integer cents. Stock changes only via `stock_movements`. See README "Data rules".
- New schema change = new file in `src-tauri/migrations/` and an entry in `MIGRATIONS` (`src-tauri/src/db/mod.rs`).
- Before pushing: `npm run lint`, `npm run check`, `npm test`, `npm run build`, and in `src-tauri/`:
  `cargo fmt`, `cargo clippy --all-targets -- -D warnings`, `cargo test`.
- Commits and PR titles use Conventional Commits (`feat(scope): …`, `fix: …`, `docs: …`, `chore: …`).
