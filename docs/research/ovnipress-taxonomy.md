# Ovnipress catalog: how a comic shop tags its stock

Source: https://www.ovnipress.net (Tiendanube store), read on 2026-12-13/14 (UTC-3).
Based on 1,001 of the 1,641 products in its sitemap, spread evenly. See [`seed/`](../../seed/README.md).

## Main finding

Ovnipress barely uses tags. Only 18 of 1,001 products have any (`ECC`, `ECC Argentina`, `Comic`,
`Planeta`), and the brand field is always empty. The **category tree does all the work**, and it mixes
five different ideas in one menu: type, publisher, line, character and series. Authors, format, pages
and ISBN are typed by hand into the description.

We should not copy that tree. Separate tag groups give the same navigation without the mixing.

## Tag groups found

Counts are products in the sample.

| Group     | Where Ovnipress puts it    | Real values                                                                                                                                                            |
| --------- | -------------------------- | ---------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Type      | Top category               | Cómics (656), Manga (229), Infantil/Juvenil (13)                                                                                                                       |
| Origin    | Category                   | Nacional, under Cómics. Manhwa appears once as a "genre"                                                                                                               |
| Publisher | Category, or nowhere       | Ovni Press (548), Planeta (160), Moztros (114), Panini (42), Hotel de las Ideas (34), Kemuri (26), Distrito Manga (20), ECC (17), Capitán Ediciones (8), Minotauro (4) |
| Brand     | Category                   | DC Comics, Marvel, Star Wars, Disney, TMNT, MOTU                                                                                                                       |
| Line      | Category                   | Black Label (49), Absolute, Esenciales DC, Vértigo, Ovni Manga, Planeta Manga, Moztros Manga                                                                           |
| Character | Category                   | Batman (161), Superman (33), Liga de la Justicia (30), Flash, Green Lantern, Wonder Woman, Nightwing                                                                   |
| Series    | Category, and in the title | Attack on Titan (39), Soul Eater, La espada del inmortal, Akira, Vinland Saga                                                                                          |
| Genre     | Description, 12 products   | Seinen, Shônen (also "Shounen"), Shôjo, Yuri, Kodomo                                                                                                                   |
| Binding   | Description ("Formato:")   | Libro, with no detail (564), con sobrecubierta, con solapas, tapa dura, tapa blanda                                                                                    |
| Edition   | Title                      | 2DA EDICIÓN, 3RA ED., Edición Absoluta, Deluxe, Limitada                                                                                                               |
| Variant   | Title                      | Tapa Alternativa, Variante 2 (with the cover artist)                                                                                                                   |

Not found anywhere in the sample: preorder (preventa), release date, age rating, language, author roles
(one exception in 1,001). A shop needs some of these, but Ovnipress can't show us how to name them.

## Mapping to our schema

`products` in `src-tauri/db/migrations/0001_init.sql`:

| Ovnipress fact       | Filled | Our column       | Fit                                                                     |
| -------------------- | ------ | ---------------- | ----------------------------------------------------------------------- |
| Title                | 100%   | `title`          | OK                                                                      |
| Series from title    | 59%    | `series`         | OK as text, but spelling varies ("Universo Araña" and "Universo-Araña") |
| "Vol. 3"             | 55%    | `volume`         | OK. Text, so it needs numeric sorting (2 before 10)                     |
| "#3"                 | 4%     | `issue_number`   | OK                                                                      |
| "(DE 9)"             | 1%     | none             | Missing: total issues in a series                                       |
| Publisher            | 97%    | `publisher_id`   | OK. Mostly worked out from the ISBN prefix or category                  |
| Type                 | 90%    | `kind`           | `comic` covers both comics and manga: they need to be told apart        |
| Authors              | 97%    | `authors`        | One text field: can't filter by author or store roles                   |
| Binding              | 36%    | `format`         | OK, best as a fixed list                                                |
| Pages, size          | 94%    | none             | Missing, low priority                                                   |
| Edition, variant     | 7%     | none             | Missing                                                                 |
| US issues collected  | 37%    | none             | Missing, optional. Customers do ask "which issues does this include?"   |
| Line, character, etc | -      | none             | Missing: needs tags                                                     |
| ISBN                 | 95%    | `isbn` UNIQUE    | **Conflict**, see below                                                 |
| Barcode              | 33%    | `barcode` UNIQUE | **Conflict**, see below                                                 |
| Price                | 100%   | `price_cents`    | OK. 1,001 products share 97 prices, which suits bulk changes by price   |

## Data problems to design for

1. **Rounded SKUs.** 642 of 1,001 SKUs are ISBNs damaged by a spreadsheet (`9789880000000`). Any
   CSV/Excel import must reject codes ending in six zeros. One of them, `9789500000000`, even passes
   the ISBN check digit, so checking the digit is not enough.
2. **Shared codes.** 9 ISBNs are used by 19 products: variant covers, reprints, bundles and typing
   mistakes. Three variants of "Superman Spider-Man #1" share one barcode. Our UNIQUE rule would refuse
   the second one, and a scan has to let the seller choose.
3. **Wrong codes.** Of the 321 products with both a valid ISBN and an undamaged SKU, 19 disagree.
   Scan the physical book instead of trusting imported codes.

## Proposed schema change (next session)

- `tags (id, grp, name)`, unique on group and name, and `product_tags (product_id, tag_id)`. Groups:
  `type`, `origin`, `brand`, `line`, `character`, `genre`, `age`.
- `contributors (id, name)` and `product_contributors (product_id, contributor_id, role)`, where role
  may be unknown. Keep `authors` as display text.
- New `products` columns: `edition`, `variant`, `release_date`, `preorder`, `pages`, `series_total`.
- Allow shared barcodes, with a picker when a scan matches more than one product.
- `genre` and `age` start from our own short list, because the source has almost none.
