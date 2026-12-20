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

## Merch sizes and colors (built)

16. **Sizes and colors** ("talles"): each size or color of a merch item is its own product, with its own internal
    code and stock, and the size in `variant`. In the form of a saved merch item, "Agregar talles" takes a list
    separated by commas (`S, M, L, XL` or `Negra S, Negra M`) and the initial stock of each (0 if left empty).
    Each one is created as a new product. (Owner, 2026-12-19.)
17. New sizes copy from the original its title, price, cost and its Categoría, Marca and Personaje tags. After
    that each one is edited on its own, its price too. (Owner, 2026-12-19.)
18. "Agregar talles" is refused while the original has no size: the app asks to write it first, so no item of the
    group is left without one. (Owner, 2026-12-19.)
19. Two merch products with the same title can't have the same size, case ignored. Saving one is refused, in the
    form and in "Agregar talles". If one size of the list is refused, none is created. Every way of loading a
    product goes through this check, so no repeated size can be loaded (owner, 2026-12-19). Only active products
    count (rule 8): no screen deactivates products today. When one is built, decide whether inactive ones count too
    (to-do in Trailhead). (Owner, 2026-12-19.)
20. Sizes are listed together, in the order they were created. (Owner, 2026-12-19.)
21. Sizes are only for merch. Variant covers of books and comics work as before. Sizes and colors are free text:
    there is no size × color table. (Owner, 2026-12-19.)

## Not built yet

15. Renaming or removing a category. Rule 13 allows editing the list, but today the app can only add.

## Not decided

- Merch labels: see `docs/merch.md` until it is resolved.
