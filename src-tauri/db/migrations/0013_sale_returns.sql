-- Returning part of a sale (sales rules 12 and 13). The sale and its lines never change: each return is a row
-- here, with the units, the money and the method it went back by. The stock comes back through
-- `stock_movements`.
CREATE TABLE sale_returns (
    id             INTEGER PRIMARY KEY,
    sale_id        INTEGER NOT NULL REFERENCES sales (id),
    payment_method TEXT    NOT NULL CHECK (payment_method IN ('cash', 'card', 'transfer', 'other')),
    total_cents    INTEGER NOT NULL CHECK (total_cents >= 0),
    created_at     TEXT    NOT NULL DEFAULT (datetime('now'))
);
CREATE INDEX sale_returns_sale ON sale_returns (sale_id);
CREATE INDEX sale_returns_created ON sale_returns (created_at);

CREATE TABLE sale_return_items (
    id           INTEGER PRIMARY KEY,
    return_id    INTEGER NOT NULL REFERENCES sale_returns (id),
    sale_item_id INTEGER NOT NULL REFERENCES sale_items (id),
    qty          INTEGER NOT NULL CHECK (qty > 0),
    amount_cents INTEGER NOT NULL CHECK (amount_cents >= 0)
);
CREATE INDEX sale_return_items_return ON sale_return_items (return_id);
CREATE INDEX sale_return_items_item ON sale_return_items (sale_item_id);
