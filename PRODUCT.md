# Product

<!-- impeccable:product-schema 1 -->

## Platform

web

(Desktop app: Tauri 2 window using the system web view, SvelteKit static SPA. Runs on Linux and Windows.)

## Users

**Primary: the clerk at the counter.** Shop staff ring up sales while customers wait in line. They have a barcode scanner in one hand and the keyboard in front of them. Each sale needs to be fast, readable at a glance, and impossible to get wrong.

**Secondary: the owner/manager.** Works on the catalog, stock and prices outside of rush moments, often after hours. That includes bulk price changes and the daily sales review. There are no users or roles: everyone uses the same screens. The app only locks with one shared password per PC (see `docs/negocio/access.md`).

## Product Purpose

Point of sale and inventory for a bookstore / comic book shop: catalog, stock, prices and sales in one small desktop app. Success means the clerk finishes a sale without touching the mouse, stock and money always add up, and the owner can change many prices at once without a spreadsheet.

## Positioning

Built first for one known client shop, not as a general product. It may be generalized later. It knows about books and comics: ISBN, series and issue numbers, volumes and formats are part of the data model. It runs on the shop's own low-end PCs with a local SQLite database, so the counter works without internet. Two PCs can share one database on the internet (decision 0009), and still sell when the connection drops.

## Operating Context

- Shop counter, low-end PC, ordinary monitor, often with no time to read.
- The barcode scanner works as keyboard input. On the Sale screen, scanning adds the item to the cart.
- Keyboard-first navigation: `F1` Vender, `F2` Catálogo, `F3` Precios, `F4` Ventas, `F5` Copias, `F6` Historial, `F7` Conexión, `F8` Reportes, `F12` Completar venta.
- Payment methods are recorded per sale, two at most. A discount can be applied per product and per sale; books and comics get 10 % off at most.
- Planned (the "Grow" list in Trailhead): more reports (best sellers, free date range), suppliers and purchase orders, receipts.

## Capabilities and Constraints

- Built today: the Sale screen (scan or search, cart, discount, payment method, complete), the catalog with stock, bulk price changes (set / amount / percent, kept as batches), daily sales, sales by month, an undo history (sales, bulk price changes, manual stock changes), and database backups (automatic, on demand, restore, spreadsheet export).
- **Language and currency: Spanish (Argentina), pesos (ARS).** Cents show only when a price has them. Code, comments and database codes stay in English.
- Must stay fast on low-end PCs: no heavy UI libraries, no animations, no big fonts or images.
- The UI is flat: no rounded corners, no shadows.
- Money is integer cents. Stock changes only through `stock_movements`. Price history is kept in `price_changes`.
- Product kinds: `book`, `comic`, `other`. `other` is merch (cups, T-shirts, toys) and shows as "Merch"; each merch item has a category tag. Plan: `docs/merch.md`.
- Undecided: the receipt format and printer hardware, and the role split between clerk and owner.

## Brand Commitments

- Working name: "Library System". No logo or brand assets beyond the default favicon. The client's shop name and identity have not been provided yet.
- The full design pass is done together with the owner (Tadeo), not decided alone.

## Evidence on Hand

- No real catalog data, screenshots or client assets in the repo yet. Don't make up shop names, titles or sales figures as if they were real.
- The client's bulk-price request is recorded as a Done card in Trailhead ("Option to change multiple prices at once…").

## Product Principles

1. **The counter comes first.** Any change that slows a sale or makes the clerk reach for the mouse needs a strong reason.
2. **Keyboard and scanner are the main input.** Every main action has a key, and focus always goes back to where the next scan lands.
3. **Numbers must be trustworthy.** Totals, stock and price changes are exact and auditable. Never hide or round away money.
4. **Light on the machine.** It has to run smoothly on an old PC. Leave out anything that costs speed without helping the task.
5. **Plain and direct.** Spanish wording a clerk understands right away. Errors say what to do next.

## Accessibility & Inclusion

No formal standard set. Practical needs: text that is easy to read on low-quality monitors, enough contrast for a bright shop, and full keyboard operation.
