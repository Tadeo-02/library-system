---
version: 1
slug: "src-routes-layout-svelte"
primary_target: "src/routes/+layout.svelte"
related_targets: ["src/routes/+page.svelte","src/routes/catalog/+page.svelte","src/routes/prices/+page.svelte","src/routes/sales/+page.svelte"]
---

# Surface brief: app shell and all screens (Sale, Catalog, Bulk prices, Sales)

- Scope: replacement visual world for the whole app: `+layout.svelte`, `app.css`, the four routes, `ProductForm.svelte`.
- Mode: Operate.
- Audience/job: counter clerk mid-sale (primary); owner editing catalog and prices (secondary). See PRODUCT.md.
- At a glance from a step away: last scanned item, total to charge.
- Constraints: flat (no radius, no shadows), no animations, fast on low-end PCs, small self-hosted font only, light/dark unknown (design for bright light and small monitors: light ground, high contrast).
- Must not: feel gimmicky/themed; make clickable things hard to tell apart.
- Copy stays as-is (English) in this pass; the Spanish/ARS migration is a separate task.
- Open: receipt look, role split.

## Direction contract

THESIS: The app reads like a distributor order catalog put to work: dense ruled listings, a condensed caps voice, solid color section tabs. It refuses the generic SaaS POS (sidebar, soft cards, one blue accent).

OWN-WORLD: Bright white ground, near-black ink (#141414), solid process yellow (#ffd400) for the active section, selection and the charge action, and process cyan (#0090d0) for info tags. 1px gray row rules, 2px black frame rules, a 6px black top rule on featured entries. Archivo Narrow 700 caps for headers, tabs, labels and buttons; system sans for data; tabular numerals everywhere. Buttons are solid blocks with black borders. Nothing is rounded, shaded or animated.

STORY: The clerk scans; the item lands as a featured listing with its price large. The cart lines below confirm it. A step away, they read the yellow total and press F12. The owner filters listings, picks rows, previews old (struck) to new prices and applies.

FIRST VIEWPORT: Black top bar (brand, F-key tabs with the active one in solid yellow, status at right). Sale: left work column with the framed scan bar, then the featured last-scanned listing (code, title caps 34px, meta, price 40px), then cart table with locked columns. Right 380px rail: subtotal, discount, payment segmented control, then a black total slab pinned to the bottom with 64px yellow numerals and a full-width yellow "Complete sale F12" block.

FORM: Grounded candidate 5 of 7 (distributor order catalog), seed:8ec51e74c05ff56b. Raises: locked columns + fixed tabular cells (split-flap); last-scanned owns a fixed stage (vertical feed); old price struck beside new (ticket wallet); stock as exact-length bar vs minimum (labanotation).

FINISH: "unreviewed and undocumented is unfinished; this build ends with the finish review, the verdict, DESIGN.md, and every shipping raster carrying its provenance"

## Cited adaptations

- Total numerals: 64px at widths above 1180px (360px rail); 56px at 1180px and below (320px rail) so the longest realistic total still fits the rail without wrapping.
- Stage title/price: 34px/40px, stepping to 28px/32px at 1180px and below with a 120px meta column.
- Cyan #0090d0 → #0072b0 for contrast of small white text.
- Stock-vs-minimum bar deferred until `min_stock` is exposed by the API.
