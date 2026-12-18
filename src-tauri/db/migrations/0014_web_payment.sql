-- A new payment method, `web` ("Web (ya pagado)"): a preorder paid on the shop's website, sold in the app when
-- the customer picks it up (sales rules 24 and 25). It is never a second method. A CHECK can't be changed in
-- place, so `sales` and `sale_returns` are rebuilt with the same ids. Copying rows fires no trigger.

CREATE TABLE sales_new (
    id                    INTEGER PRIMARY KEY,
    status                TEXT    NOT NULL DEFAULT 'completed' CHECK (status IN ('completed', 'voided')),
    payment_method        TEXT    NOT NULL CHECK (payment_method IN ('cash', 'card', 'transfer', 'other', 'web')),
    subtotal_cents        INTEGER NOT NULL CHECK (subtotal_cents >= 0),
    discount_cents        INTEGER NOT NULL DEFAULT 0 CHECK (discount_cents >= 0),
    total_cents           INTEGER NOT NULL CHECK (total_cents >= 0),
    note                  TEXT,
    created_at            TEXT    NOT NULL DEFAULT (datetime('now')),
    request_id            TEXT,
    sold_at               TEXT,
    second_payment_method TEXT
        CHECK (second_payment_method IS NULL
               OR (second_payment_method IN ('cash', 'card', 'transfer', 'other')
                   AND second_payment_method <> payment_method AND payment_method <> 'web')),
    second_payment_cents  INTEGER
        CHECK ((second_payment_cents IS NULL) = (second_payment_method IS NULL)
               AND (second_payment_cents IS NULL OR (second_payment_cents > 0 AND second_payment_cents < total_cents)))
);

INSERT INTO sales_new (id, status, payment_method, subtotal_cents, discount_cents, total_cents, note, created_at,
                       request_id, sold_at, second_payment_method, second_payment_cents)
SELECT id, status, payment_method, subtotal_cents, discount_cents, total_cents, note, created_at,
       request_id, sold_at, second_payment_method, second_payment_cents
  FROM sales;

DROP TABLE sales;
ALTER TABLE sales_new RENAME TO sales;

CREATE INDEX sales_created ON sales (created_at);
CREATE UNIQUE INDEX sales_request_id ON sales (request_id);
CREATE INDEX sales_sold ON sales (sold_at);

CREATE TABLE sale_returns_new (
    id             INTEGER PRIMARY KEY,
    sale_id        INTEGER NOT NULL REFERENCES sales (id),
    payment_method TEXT    NOT NULL CHECK (payment_method IN ('cash', 'card', 'transfer', 'other', 'web')),
    total_cents    INTEGER NOT NULL CHECK (total_cents >= 0),
    created_at     TEXT    NOT NULL DEFAULT (datetime('now'))
);

INSERT INTO sale_returns_new (id, sale_id, payment_method, total_cents, created_at)
SELECT id, sale_id, payment_method, total_cents, created_at FROM sale_returns;

DROP TABLE sale_returns;
ALTER TABLE sale_returns_new RENAME TO sale_returns;

CREATE INDEX sale_returns_sale ON sale_returns (sale_id);
CREATE INDEX sale_returns_created ON sale_returns (created_at);
