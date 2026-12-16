# 0006 Merch is kind "other" with a category tag

Status: accepted.

**Context.** The shop sells cups, T-shirts and toys besides books and comics.

**Decision.** Merch uses the existing kind `other`, shown as "Merch". Its category is a tag in a new group,
`category`, required for merch. Each size or color is its own product. Full plan: `docs/merch.md`.

**Consequences.** No data move and no new table. Filters work as they do for other tags. Merch has no ISBN or
barcode and is identified by the internal code (`sku`), which every product can have. A book or comic can't
become merch (owner, 2026-12-16).
