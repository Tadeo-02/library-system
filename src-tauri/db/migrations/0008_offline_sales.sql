-- Online mode (decision 0009). Two changes the server needs for sales made without a connection.
--
-- 1. A new stock reason, `auto_adjustment`: the server adds it when an offline sale arrives with stock already
--    short (stock rule 10). A CHECK can't be changed in place, so the table is rebuilt with the same ids.
-- 2. `sales.sold_at`: when the sale really happened. `created_at` stays as when it was saved. An offline sale
--    counts on the day it was made (sales rule 26). Older sales happened when they were saved.

DROP TRIGGER stock_movements_apply;

CREATE TABLE stock_movements_new (
    id         INTEGER PRIMARY KEY,
    product_id INTEGER NOT NULL REFERENCES products (id),
    qty_delta  INTEGER NOT NULL CHECK (qty_delta <> 0),
    reason     TEXT    NOT NULL CHECK (reason IN ('initial', 'purchase', 'sale', 'return', 'adjustment', 'loss',
                                                  'auto_adjustment')),
    sale_id    INTEGER REFERENCES sales (id),
    note       TEXT,
    created_at TEXT    NOT NULL DEFAULT (datetime('now')),
    undoes     INTEGER REFERENCES stock_movements (id)
);

-- Copying rows doesn't fire the trigger, so stock_qty doesn't change.
INSERT INTO stock_movements_new (id, product_id, qty_delta, reason, sale_id, note, created_at, undoes)
SELECT id, product_id, qty_delta, reason, sale_id, note, created_at, undoes FROM stock_movements;

DROP TABLE stock_movements;
ALTER TABLE stock_movements_new RENAME TO stock_movements;

CREATE INDEX stock_movements_product ON stock_movements (product_id, created_at);
CREATE INDEX stock_movements_undoes  ON stock_movements (undoes);

CREATE TRIGGER stock_movements_apply AFTER INSERT ON stock_movements
BEGIN
    UPDATE products
       SET stock_qty = stock_qty + NEW.qty_delta,
           updated_at = datetime('now')
     WHERE id = NEW.product_id;
END;

ALTER TABLE sales ADD COLUMN sold_at TEXT;
UPDATE sales SET sold_at = created_at;
CREATE INDEX sales_sold ON sales (sold_at);
