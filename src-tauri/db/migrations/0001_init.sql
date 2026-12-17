-- Money is stored as integer cents. Never use floating point for money.
-- Times are ISO-8601 UTC text (datetime('now')).

CREATE TABLE publishers (
    id         INTEGER PRIMARY KEY,
    name       TEXT    NOT NULL UNIQUE COLLATE NOCASE,
    created_at TEXT    NOT NULL DEFAULT (datetime('now'))
);

CREATE TABLE suppliers (
    id         INTEGER PRIMARY KEY,
    name       TEXT    NOT NULL UNIQUE COLLATE NOCASE,
    phone      TEXT,
    email      TEXT,
    notes      TEXT,
    created_at TEXT    NOT NULL DEFAULT (datetime('now'))
);

-- One row per sellable title: a book, a comic issue, or another item (merch, bags...).
CREATE TABLE products (
    id           INTEGER PRIMARY KEY,
    kind         TEXT    NOT NULL CHECK (kind IN ('book', 'comic', 'other')),
    sku          TEXT    UNIQUE,
    isbn         TEXT    UNIQUE,
    barcode      TEXT    UNIQUE,
    title        TEXT    NOT NULL,
    subtitle     TEXT,
    authors      TEXT,                    -- display text, e.g. "Moore, Alan; Gibbons, Dave"
    publisher_id INTEGER REFERENCES publishers (id),
    supplier_id  INTEGER REFERENCES suppliers (id),
    series       TEXT,                    -- comics: series name
    issue_number TEXT,                    -- comics: "1", "1A", "Annual 2"
    volume       TEXT,
    language     TEXT,
    format       TEXT,                    -- paperback, hardcover, single issue, TPB...
    price_cents  INTEGER NOT NULL DEFAULT 0 CHECK (price_cents >= 0),
    cost_cents   INTEGER NOT NULL DEFAULT 0 CHECK (cost_cents >= 0),
    stock_qty    INTEGER NOT NULL DEFAULT 0, -- kept in sync by stock_movements trigger
    min_stock    INTEGER NOT NULL DEFAULT 0 CHECK (min_stock >= 0),
    active       INTEGER NOT NULL DEFAULT 1 CHECK (active IN (0, 1)),
    created_at   TEXT    NOT NULL DEFAULT (datetime('now')),
    updated_at   TEXT    NOT NULL DEFAULT (datetime('now'))
);
CREATE INDEX products_title  ON products (title COLLATE NOCASE);
CREATE INDEX products_series ON products (series COLLATE NOCASE, issue_number);
CREATE INDEX products_kind   ON products (kind, active);

-- Every stock change is a movement, so stock is auditable.
CREATE TABLE stock_movements (
    id         INTEGER PRIMARY KEY,
    product_id INTEGER NOT NULL REFERENCES products (id),
    qty_delta  INTEGER NOT NULL CHECK (qty_delta <> 0),
    reason     TEXT    NOT NULL CHECK (reason IN ('initial', 'purchase', 'sale', 'return', 'adjustment', 'loss')),
    sale_id    INTEGER REFERENCES sales (id),
    note       TEXT,
    created_at TEXT    NOT NULL DEFAULT (datetime('now'))
);
CREATE INDEX stock_movements_product ON stock_movements (product_id, created_at);

CREATE TRIGGER stock_movements_apply AFTER INSERT ON stock_movements
BEGIN
    UPDATE products
       SET stock_qty = stock_qty + NEW.qty_delta,
           updated_at = datetime('now')
     WHERE id = NEW.product_id;
END;

-- Price history. Bulk changes share one batch (client request: change many prices at once).
CREATE TABLE price_change_batches (
    id         INTEGER PRIMARY KEY,
    mode       TEXT    NOT NULL CHECK (mode IN ('set', 'amount', 'percent')),
    value      INTEGER NOT NULL,          -- cents for set/amount, basis points for percent (1000 = 10%)
    note       TEXT,
    created_at TEXT    NOT NULL DEFAULT (datetime('now'))
);

CREATE TABLE price_changes (
    id              INTEGER PRIMARY KEY,
    product_id      INTEGER NOT NULL REFERENCES products (id),
    batch_id        INTEGER REFERENCES price_change_batches (id),
    old_price_cents INTEGER NOT NULL,
    new_price_cents INTEGER NOT NULL,
    created_at      TEXT    NOT NULL DEFAULT (datetime('now'))
);
CREATE INDEX price_changes_product ON price_changes (product_id, created_at);

CREATE TRIGGER products_price_history AFTER UPDATE OF price_cents ON products
WHEN OLD.price_cents <> NEW.price_cents
BEGIN
    INSERT INTO price_changes (product_id, batch_id, old_price_cents, new_price_cents)
    VALUES (NEW.id, (SELECT value FROM app_state WHERE key = 'current_price_batch'),
            OLD.price_cents, NEW.price_cents);
END;

-- Small key/value store for app state (e.g. the price batch being applied).
CREATE TABLE app_state (
    key   TEXT PRIMARY KEY,
    value
);

CREATE TABLE sales (
    id             INTEGER PRIMARY KEY,
    status         TEXT    NOT NULL DEFAULT 'completed' CHECK (status IN ('completed', 'voided')),
    payment_method TEXT    NOT NULL CHECK (payment_method IN ('cash', 'card', 'transfer', 'other')),
    subtotal_cents INTEGER NOT NULL CHECK (subtotal_cents >= 0),
    discount_cents INTEGER NOT NULL DEFAULT 0 CHECK (discount_cents >= 0),
    total_cents    INTEGER NOT NULL CHECK (total_cents >= 0),
    note           TEXT,
    created_at     TEXT    NOT NULL DEFAULT (datetime('now'))
);
CREATE INDEX sales_created ON sales (created_at);

CREATE TABLE sale_items (
    id               INTEGER PRIMARY KEY,
    sale_id          INTEGER NOT NULL REFERENCES sales (id) ON DELETE CASCADE,
    product_id       INTEGER NOT NULL REFERENCES products (id),
    title            TEXT    NOT NULL,     -- snapshot at sale time
    qty              INTEGER NOT NULL CHECK (qty > 0),
    unit_price_cents INTEGER NOT NULL CHECK (unit_price_cents >= 0),
    line_total_cents INTEGER NOT NULL CHECK (line_total_cents >= 0)
);
CREATE INDEX sale_items_sale ON sale_items (sale_id);
