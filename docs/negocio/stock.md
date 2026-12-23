# Stock

## Built

1. Stock changes only by a row in `stock_movements`. A trigger keeps `products.stock_qty` in sync.
2. Stock never goes below zero, by any path: sale, manual change or undo.
3. Reasons and their sign:

   | Reason            | On screen         | Sign   | Who writes it                                                           |
   | ----------------- | ----------------- | ------ | ----------------------------------------------------------------------- |
   | `initial`         | Inicial           | +      | creating a product, or bringing back an inactive size (catalog rule 29) |
   | `purchase`        | Compra            | +      | by hand                                                                 |
   | `return`          | Devolución        | +      | by hand, or voiding a sale                                              |
   | `adjustment`      | Ajuste            | + or − | by hand                                                                 |
   | `loss`            | Pérdida           | −      | by hand, or a damaged return (sales rule 29)                            |
   | `sale`            | Venta             | −      | a sale                                                                  |
   | `auto_adjustment` | Ajuste automático | +      | the server (rule 10); a fair sale (sales rule 21)                       |

4. A movement is never 0.
5. Undoing a manual movement, or the loss of a damaged return (sales rule 29), adds the opposite one, with `undoes` set. Each one can be undone once. Sale
   movements and `initial` can't be undone this way: void the sale instead.
6. `products.stock_qty` is never typed in the product form after creation.

## Preorders

Decision: [0010](../decisiones/0010-preorders-sold-on-the-website.md), which replaces 0008. Built (2026-12-18):
there is nothing to check here (rule 8), and the pickup is sales rules 24 and 25.

7. Preorders are sold and prepaid on the shop's website, which doesn't sync with the app. At the counter the shop
   only makes the invoice. There are no deposits (seña). (Owner, 2026-12-16.) So the app doesn't record the
   preorder or its payment, and who prepaid is tracked by the website.
8. When the copies arrive, the shop loads them as a `purchase` and turns off `is_preorder`. A preorder product
   never has stock for copies that haven't arrived. `is_preorder` is only a label in the catalog. The app
   doesn't check this: it is the shop's practice, and `is_preorder` blocks nothing. (Owner, 2026-12-18.)
9. When the customer picks up the copy, the clerk sells it in the app at the price of the day the customer paid
   on the website ([sales.md](sales.md) rules 24 and 25).

## Online mode (built; on once there is a server: PR 5)

Decision: [0009](../decisiones/0009-online-database-offline-sales.md).

10. A sale made without a connection can reach the server when its stock is already short, because the other PC
    sold too, or because the PC's copy was wrong (sales rule 14). The item was in the clerk's hand, so the count
    was wrong. The server first adds an `auto_adjustment` ("Ajuste automático") for the missing quantity, then
    saves the sale. Stock stays at 0 or more (rule 2). It has its own reason so the history tells it apart from
    a correction by hand; adding it to the `reason` check needs a migration. (Owner, 2026-12-16.)
11. Its note is `Venta sin conexión: faltaba stock`, and it carries the sale's id. It can't be undone by hand, like
    a sale's movements. Voiding the sale gives the stock back as usual (sales rule 7). (Owner, 2026-12-16.)

## Purchases (built)

12. A `purchase` carries the cost paid (required, rule 13), besides the note. That is enough for something
    bought from a private person ("por particular"). A purchase of an item later sold at a fair can be loaded with its real, earlier
    date (sales rule 18). (Owner, 2026-12-16.)
13. The cost of a purchase stays on the purchase only: it never changes the product's cost (`cost_cents`).
    The clerk types the cost per unit or the total, whichever they have, and the app works out the other. The
    app stores the total, which is always exact; the cost per unit is shown worked out from it. (The owner left
    this to us, 2026-12-16.) The cost is required: a purchase without it is not saved. (Owner, 2026-12-16.) It
    is `stock_movements.cost_cents`; purchases from before it have none. A cost of $0 is accepted: a clerk who
    wants to skip it could type $1 anyway. (Owner, 2026-12-17.)
14. The earlier date of a purchase (sales rule 18) is an optional field, "Fecha real (si se vendió en una
    feria)". The app can't check that it was for a fair: the field's name is enough. The date may be before the
    product was created, because the product is often loaded after the fair. (Owner, 2026-12-17.)

## Counting stock in online mode (built; on once there is a server: PR 5)

14. The server knows when each PC last synced. Before a stock change by hand, if another PC hasn't synced in the
    last 10 minutes, the app warns that it may have sales not sent yet, so a count made now can end up off by
    those sales. It warns; it doesn't block. (Owner, 2026-12-16.)

## Not used

- `min_stock` exists in the database but nothing uses it, and the owner doesn't think it is needed. Don't build
  on it without asking. It may serve reports later.
