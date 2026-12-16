# 0001 Local desktop app: Tauri, SvelteKit, SQLite

Status: accepted. Changed in part by 0009: the local SQLite file stays, and a database on the internet can be
added as the truth for two PCs.

**Context.** One shop, low-end PCs, internet not guaranteed, no money for a subscription.

**Decision.** A Tauri 2 window with a static SvelteKit SPA, and one local SQLite file (WAL mode) via `rusqlite`.

**Consequences.** Small and fast, works offline. Safety depends on backups (see `docs/continuidad.md`). Two
PCs share data through a server, and selling still works offline: see 0009.
