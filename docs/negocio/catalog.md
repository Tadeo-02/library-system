# Catalog

## Built

1. Every product has a kind: `book`, `comic` or `other` (merch), and a title.
2. Merch (`other`) must have one category tag. Saving without one is refused.
3. ISBNs and barcodes can be shared by several products (variant covers, reprints). Saving a code that another
   product has needs a second click. A scan that finds several products lets the seller pick.
4. Codes are saved without hyphens or spaces. A code that a spreadsheet rounded (e.g. `9.78E+12`) is refused.
5. `products.authors` is display text, written from `product_contributors`. Change the contributors, never this
   text.
6. Tags live in fixed groups, so "Batman" the character never mixes with a series or a line.
7. Pages and series total are more than 0 if set. The release date is a real `YYYY-MM-DD`.
8. Products with `active = 0` are left out of search, scan and export. No screen sets it today.

## Not decided

## Not built yet

9. **Discontinued**, a mark apart from `active`. Discontinued means it can't be ordered again; the product still
   sells while it has stock and is still found by search and scan. `active = 0` keeps meaning hidden. (Owner,
   2026-12-16.)

- Merch sizes, internal codes and labels: see `docs/merch.md` until it is resolved.
