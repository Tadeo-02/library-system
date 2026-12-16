# Stock

## Built

1. Stock changes only by a row in `stock_movements`. A trigger keeps `products.stock_qty` in sync.
2. Stock never goes below zero, by any path: sale, manual change or undo.
3. Reasons and their sign:

   | Reason       | On screen  | Sign   | Who writes it              |
   | ------------ | ---------- | ------ | -------------------------- |
   | `initial`    | Inicial    | +      | creating a product         |
   | `purchase`   | Compra     | +      | by hand                    |
   | `return`     | Devolución | +      | by hand, or voiding a sale |
   | `adjustment` | Ajuste     | + or − | by hand                    |
   | `loss`       | Pérdida    | −      | by hand                    |
   | `sale`       | Venta      | −      | a sale                     |

4. A movement is never 0.
5. Undoing a manual movement adds the opposite one, with `undoes` set. Each one can be undone once. Sale
   movements and `initial` can't be undone this way: void the sale instead.
6. `products.stock_qty` is never typed in the product form after creation.

## Preorders

Decision: [0008](../decisiones/0008-preorders-share-product-stock.md).

7. A preorder product uses its normal stock. The shop loads the copies it expects (a `purchase`), and the
   customer pays the full price as a normal sale. There are no deposits (seña).
8. When the copies arrive, the shop turns off `is_preorder`. If fewer or more arrive, they fix it with an
   adjustment or a loss.
9. The app doesn't track who prepaid a preorder or whether they took their copy. The shop doesn't need it.
   (Owner, 2026-12-16.)

## Not used

- `min_stock` exists in the database but nothing uses it, and the owner doesn't think it is needed. Don't build
  on it without asking. It may serve reports later.
