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
9. **Internal code** (`sku`, "Código interno"): a plain number the app gives every product when it is created,
   so it never repeats. Nobody types it in or picks it: it is the next number after the highest one. Books and
   comics have one too, besides their ISBN. Clerks type it by hand to find a product on the sale screen or in
   search; it isn't printed as a barcode. (Owner, 2026-12-16.) Products from before got their id as their code.
10. Merch has no ISBN and no barcode: its only code is the internal code. Saving merch with an ISBN or a barcode is refused;
    the form doesn't show either field. (Owner, 2026-12-16.)
11. Merch is never a preorder. Saving it as one is refused. (Owner, 2026-12-16.)
12. A book or comic can't be turned into merch. (Owner, 2026-12-16.)
13. Merch categories are an open list: the shop can add new ones from the form. (Owner, 2026-12-16.)
14. The merch form and filters show only the Categoría, Marca and Personaje tag groups. (Owner, 2026-12-16.)

## Not built yet

15. **Discontinued**, a mark apart from `active`. Discontinued means it can't be ordered again; the product still
    sells while it has stock and is still found by search and scan. `active = 0` keeps meaning hidden. (Owner,
    2026-12-16.)
16. Renaming or removing a category. Rule 13 allows editing the list, but today the app can only add.

## Not decided

- Merch sizes and labels: see `docs/merch.md` until it is resolved.
