# library-system

Read [docs/index.md](docs/index.md) first. It lists the business rules, standards and decisions, and which page
to read for each task. Its rules are strict.

- If the owner's request or the code contradicts the wiki, stop and ask the owner which one is right.
- Never invent a business rule. If the wiki doesn't answer it, or a change adds or changes a rule, propose the
  wiki update and wait for the owner's OK before building on it.
- After building anything, always run the `reviewer` subagent on it, and fix what it finds, before calling the
  work done.
- Never put `Co-Authored-By: Claude`, `Claude-Session:` or "Generated with Claude Code" in commits or PRs.
  Branch names never contain "claude". Push or open a PR only when the owner says so.
- Project management is in Trailhead, project "Library-Manager": see `docs/estandares.md` before touching it.
- Talk to the owner in short, plain Spanish sentences.
