# Prices

## Built

1. A price is integer cents, 0 or more.
2. Every price change is kept in `price_changes` (a trigger writes it). The first price, set when the product is
   created, is not a change.
3. A bulk change picks many products and applies one rule, all or nothing, under one `price_change_batches` row:
   - `set`: new price = value.
   - `amount`: new price = old + value (value may be negative).
   - `percent`: new price = old × (1 + value / 10 000). Value in basis points.
4. A bulk change is refused if any new price would be below 0, or if `percent` lowers by 100 % or more.
5. A bulk change rounds merch to the nearest $100 (`10000` cents), half away from zero, whatever the mode. Books and
   comics are never rounded (rule 8). Nobody picks the step. Rounding never takes merch below $100; only a price of
   exactly 0 stays 0. (Owner, 2026-12-17.) A price typed in the product form is saved as typed.
6. A bulk change can be previewed without saving.
7. Undoing a batch is a new batch with `undoes` set. Prices that changed again after the batch stay, unless the
   user chooses to overwrite them.

## Who sets prices

- **Books and comics** (`book`, `comic`): the price is the publisher's or importer's retail price (PVP), by law.
  See below.
- **Merch** (`other`): the shop sets its own price.

## Book prices by law (Ley 25.542)

The owner decided on 2026-12-16 that the app follows this law. Not legal advice. Checked on 2026-12-16 against
the original text on argentina.gob.ar. The owner confirmed it is still in force on 2026-12-16. If it is repealed,
ask the owner before changing these rules.

- The publisher, importer or representative sets one uniform retail price (PVP) for each book (art. 1). The
  shop doesn't choose it.
- Discounts on the PVP are capped (art. 4): up to 10 % at book fairs declared of public interest, and to
  libraries and non-profit cultural institutions. Up to 50 % to the state buying books to give away, but the shop doesn't sell to the state (owner,
  2026-12-16).
- Exempt (art. 6): used, antique and collectors' books, numbered limited editions, artistic books, books the
  publisher declared out of print, and some imported clearance stock.
- A shop may clear books it bought 18 or more months ago, without advertising it outside the shop (art. 8).
- The government has tried to repeal this law during 2026.
- In this app, `book` and `comic` count as books under this law. `other` (merch) doesn't.

### Built: no rounding, and the 10 % cap

8. A book's price is the publisher's PVP. It is never rounded. A bulk change on books is for typing in the
   publisher's new prices (e.g. the publisher's own percentage), so rounding is off for `book` and `comic`.

9. A discount on a book line can be 10 % of its PVP at most. A discount on the whole sale counts against the book
   lines too: the book part of a sale never gets more than 10 % off in total. The law allows that 10 % only at
   book fairs and for libraries and non-profit cultural institutions; the app can't know the case, so the clerk
   is responsible for it. The cap is checked on each book line: its own discount plus its share of the sale
   discount (sales rules 22 and 23). It holds at the counter, for fair sales and in the offline queue.
10. Used, antique and out-of-print books are exempt, but the app can't tell them apart today. Until it can, the
    10 % cap applies to every `book` and `comic`. This doesn't get in the way: used books are loaded as their own
    products, apart from the publisher's (they are bought because the publisher no longer has them), and they
    never carry a discount. (Owner, 2026-12-16.)

## Cost and markup (built)

11. Every product (book, comic or merch) can have its **cost** (`cost_cents`) in the form. It is typed by hand,
    in pesos like the price. The cost of a purchase still never changes it (stock rule 13). (Owner, 2026-12-19.)
12. Empty or $0 means "no cost": the database already keeps 0 when there is none. (Owner, 2026-12-19.)
13. The form shows the **markup on cost** ("recargo"): (price − cost) ÷ cost, as a whole percentage. Cost $1.000
    and price $1.600 show 60 %. Without a cost it says "Sin costo". A price below the cost shows a negative
    percentage and blocks nothing. (Owner, 2026-12-19.)
14. Cost and markup show only in the product form, never in lists: a customer can see the counter's screen.
    (Owner, 2026-12-19.)
15. A price never comes from the cost: there is no "cost + %" mode. The shop doesn't price that way (question 15
    to the shop, owner, 2026-12-19), and a book's or comic's price is the publisher's PVP (rule 8).

## Importing a publisher's list (built)

HU-41, a client request. The list comes from the publisher, with its price increases, and has the new price.
Products not in the catalog are loaded by hand. (Owner, 2026-12-19.) No publisher's list has been seen yet: the
format below is assumed, so the app finds the columns and the clerk can correct them.

16. In Precios (F3), "Importar lista de una editorial" opens an Excel (`.xlsx`, `.xls`, `.ods`) or CSV file with a
    publisher's price increases. The button opens the file, and the changes show right away. (Owner, 2026-12-19 and
    2026-12-23.)
17. The app finds the header row (lists start with a logo or a title) and the columns of the code ("ISBN", "EAN",
    "Código") and of the new price ("PVP", "Precio"). Of several price columns it takes the one that says it is
    new, else the last one that isn't an old price, a cost or a price without VAT. If it finds none, or guesses
    wrong, the clerk picks the columns, never the header row: the app works that out. (Owner, 2026-12-19 and
    2026-12-23.)
18. Each row is matched by ISBN or barcode, hyphens and spaces ignored (catalog rule 4). A code a spreadsheet
    rounded (`9.78E+12`) is reported, not used. (Owner, 2026-12-19.)
19. The file has the new price, not a percentage. The preview shows each product's old and new price and leaves
    out the ones that already have it. A lower price is applied too, and the preview marks it. (Owner,
    2026-12-19.)
20. Applying is one bulk change of kind `import`, all or nothing (rule 3), with the file's name as its note. It
    can be undone from Historial (rule 7). Books and comics aren't rounded (rule 8); merch is (rule 5). (Owner,
    2026-12-19.)
21. Rows that aren't in the catalog, or whose price can't be read, are listed apart with their code, title and
    price, to load by hand. They don't stop the rest. A row that gives one product two different prices is
    listed there too, and that product doesn't change. (Owner, 2026-12-19.) So is a row with a price of $0, e.g. a
    title out of stock: the product keeps its price. (Owner, 2026-12-23.)
22. If a code belongs to several products (variant covers), all of them take the new price. The preview shows
    them, and each one can be unticked. (Owner, 2026-12-19.)

## Rounding

- There is no legal rule or common convention for how a shop rounds its own prices in Argentina.
- **The shop rounds its own prices to $100** (`10000` cents). That is merch only. Books are never rounded (rule 8).
  (Owner, 2026-12-16.) Every bulk change does it (rule 5).
- When change can't be given exactly, the difference must favor the customer (Ley 22.802, art. 9 bis, added by
  Ley 25.954). If the app ever rounds a cash amount to pay, it rounds **down** for the customer, never up.
