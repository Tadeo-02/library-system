# Working on library-system

## Project management (Trailhead)

Tracked in Trailhead as "Library-Manager". Use the `trailhead` MCP tools; read `get_project_overview` first.

- **To-dos** are the task list. Check them off when the work is merged and verified.
- **Cards are a story map, not to-dos.** One column per activity (e.g. Catálogo, Venta, Precios), made with
  `add_column`. One card per user story, written in Spanish, in priority order:
  - `storyId`: `HU-01`, shown before the title. `update_card` and `move_card` accept it as the card.
  - `title`: short name of the story.
  - `notes`: `Como <rol>, quiero <acción>, para <beneficio>.`
  - `acceptanceCriteria`: a plain list. Trailhead numbers it AC-1, AC-2…
  - `status`: short note, e.g. `Hecho`, `En PR #4`, `Pendiente`.
  - `sideNote`: a caveat, link or open question.
- Keep the map up to date. Don't tick stories off or move them to Done: they stay in their column, and `status`
  changes.
- If the `trailhead` tools lack these fields, the MCP server is older than Trailhead. Ask the owner to reconnect
  it, and don't put story fields in the notes instead.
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
