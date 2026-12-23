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
8. Products with `active = 0` (inactive) are left out of search, scan, export, bulk price changes and imported price
   lists. The product's panel in Catálogo sets it: rules 27 to 30. The exception is undoing a bulk price change
   ([prices.md](prices.md) rule 7): it also brings back the price of products made inactive since, so they don't
   keep a wrong price when they are made active again. (Owner, 2026-12-23.)
9. **Internal code** (`sku`, "Código interno"): a plain number that never repeats. Every product has one, books
   and comics too, besides their ISBN. When a product is created with the field empty, the app gives it the next
   number after the highest one: 1, 2, 3… When it is created, the old code from the shop's previous system (the
   one on the sticker) can be typed in instead, and it can be corrected later in the form. Only digits, 6 at
   most; leading zeros are dropped, so `045213` is saved and found as `45213`. A code
   another product has is refused. Left empty when editing, the code stays as it was. Clerks type it by hand to
   find a product on the sale screen or in search; it isn't printed as a barcode. (Owner, 2026-12-16 and
   2026-12-19.) Products from before got their id as their code.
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
    product goes through this check, so no repeated size can be loaded (owner, 2026-12-19). Inactive products count
    too: editing a product into the size of an inactive one is refused, and loading that size again makes the
    inactive one active (rule 29). (Owner, 2026-12-23.)
20. Sizes are listed together, in the order they were created. (Owner, 2026-12-19.)
21. Sizes are only for merch. Variant covers of books and comics work as before. Sizes and colors are free text:
    there is no size × color table. (Owner, 2026-12-19.)

## Labels

22. The app doesn't print labels. The shop writes the internal code by hand on a sticker on each merch item: only
    the code, no title, price or barcode. (Owner, 2026-12-19.)

## Merch categories (built)

In Catálogo, "Categorías" shows the list. (Rules 15 and 23 to 26: owner, 2026-12-23.)

15. A category can be renamed, and all its products show the new name. It can't take another category's name, active
    or not, case ignored.

Categories that aren't used any more:

23. A category is never deleted: it is made inactive ("dar de baja"), and can be made active again.
24. A product can't take an inactive category. Products that already have it keep it, and are still sold and edited.
    "Agregar talles" still copies it to the new sizes, as rule 17 says.
25. Adding a category with the name of an inactive one makes that one active again.
26. An inactive category stays in the catalog filter while it has active products.

## Inactive products (built)

The same idea as inactive categories. (Rules 27 to 30: owner, 2026-12-23.)

27. A product is never deleted: it is made inactive ("desactivar"), and can be made active again ("reactivar"). Its
    internal code, stock, price and history don't change.
28. A product with stock can be made inactive. The app first warns how many units it has, and the clerk confirms.
29. Loading a merch size that an inactive product has (same title and size, case ignored), in the form or in "Agregar
    talles", makes that one active again instead of creating another. It keeps its internal code, stock and history,
    also if another code was typed. It takes the price, cost and tags just loaded, and the initial stock typed is added
    as an `initial` movement. The app says that it brought back an old one.
30. In Catálogo, "Ver desactivados" lists only the inactive products, to find one and make it active again.
