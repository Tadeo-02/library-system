-- Comic shop catalog: tags, authors with roles, editions, preorders, and shared barcodes.
-- See docs/research/ovnipress-taxonomy.md.

-- 1. Rebuild products. SQLite can't drop a UNIQUE rule in place, and ISBNs and barcodes are
--    shared in real life (variant covers, reprints). The migration runner turns foreign keys
--    off while this runs and checks them before committing.
DROP TRIGGER stock_movements_apply;
DROP TRIGGER products_price_history;

CREATE TABLE products_new (
    id           INTEGER PRIMARY KEY,
    kind         TEXT    NOT NULL CHECK (kind IN ('book', 'comic', 'other')),
    sku          TEXT    UNIQUE,
    isbn         TEXT,                    -- may be shared: variant covers, reprints
    barcode      TEXT,                    -- may be shared too
    title        TEXT    NOT NULL,
    subtitle     TEXT,
    authors      TEXT,                    -- display text, written from product_contributors
    publisher_id INTEGER REFERENCES publishers (id),
    supplier_id  INTEGER REFERENCES suppliers (id),
    series       TEXT,                    -- comics: series name
    issue_number TEXT,                    -- comics: "1", "1A", "Annual 2"
    volume       TEXT,
    series_total INTEGER CHECK (series_total > 0), -- "3 of 9": 9
    edition      TEXT,                    -- "2da edición", "Deluxe"
    variant      TEXT,                    -- "Variant 2 (Mikel Janín)"
    language     TEXT,
    format       TEXT,                    -- paperback, hardcover, single issue, TPB...
    pages        INTEGER CHECK (pages > 0),
    release_date TEXT,                    -- YYYY-MM-DD
    is_preorder  INTEGER NOT NULL DEFAULT 0 CHECK (is_preorder IN (0, 1)),
    price_cents  INTEGER NOT NULL DEFAULT 0 CHECK (price_cents >= 0),
    cost_cents   INTEGER NOT NULL DEFAULT 0 CHECK (cost_cents >= 0),
    stock_qty    INTEGER NOT NULL DEFAULT 0, -- kept in sync by stock_movements trigger
    min_stock    INTEGER NOT NULL DEFAULT 0 CHECK (min_stock >= 0),
    active       INTEGER NOT NULL DEFAULT 1 CHECK (active IN (0, 1)),
    source_url   TEXT    UNIQUE,          -- where an imported product came from
    created_at   TEXT    NOT NULL DEFAULT (datetime('now')),
    updated_at   TEXT    NOT NULL DEFAULT (datetime('now'))
);

INSERT INTO products_new
    (id, kind, sku, isbn, barcode, title, subtitle, authors, publisher_id, supplier_id, series,
     issue_number, volume, language, format, price_cents, cost_cents, stock_qty, min_stock, active,
     created_at, updated_at)
SELECT
     id, kind, sku,
     -- The app now saves numeric codes without hyphens or spaces.
     CASE WHEN REPLACE(REPLACE(isbn, '-', ''), ' ', '') GLOB '*[^0-9Xx]*'
          THEN TRIM(isbn) ELSE REPLACE(REPLACE(isbn, '-', ''), ' ', '') END,
     CASE WHEN REPLACE(REPLACE(barcode, '-', ''), ' ', '') GLOB '*[^0-9Xx]*'
          THEN TRIM(barcode) ELSE REPLACE(REPLACE(barcode, '-', ''), ' ', '') END,
     title, subtitle, authors, publisher_id, supplier_id, series,
     issue_number, volume, language, format, price_cents, cost_cents, stock_qty, min_stock, active,
     created_at, updated_at
  FROM products;

DROP TABLE products;
ALTER TABLE products_new RENAME TO products;

CREATE INDEX products_title     ON products (title COLLATE NOCASE);
CREATE INDEX products_series    ON products (series COLLATE NOCASE, issue_number);
CREATE INDEX products_kind      ON products (kind, active);
CREATE INDEX products_isbn      ON products (isbn);
CREATE INDEX products_barcode   ON products (barcode);
CREATE INDEX products_publisher ON products (publisher_id);

-- Same triggers as before the rebuild.
CREATE TRIGGER stock_movements_apply AFTER INSERT ON stock_movements
BEGIN
    UPDATE products
       SET stock_qty = stock_qty + NEW.qty_delta,
           updated_at = datetime('now')
     WHERE id = NEW.product_id;
END;

CREATE TRIGGER products_price_history AFTER UPDATE OF price_cents ON products
WHEN OLD.price_cents <> NEW.price_cents
BEGIN
    INSERT INTO price_changes (product_id, batch_id, old_price_cents, new_price_cents)
    VALUES (NEW.id, (SELECT value FROM app_state WHERE key = 'current_price_batch'),
            OLD.price_cents, NEW.price_cents);
END;

-- 2. Tags, in fixed groups so "Batman" the character never mixes with a series or a line.
CREATE TABLE tag_groups (
    id   INTEGER PRIMARY KEY,             -- also the display order
    key  TEXT NOT NULL UNIQUE,
    name TEXT NOT NULL
);
INSERT INTO tag_groups (id, key, name) VALUES
    (1, 'type', 'Type'),
    (2, 'origin', 'Origin'),
    (3, 'brand', 'Brand'),
    (4, 'line', 'Line'),                  -- publisher line: Black Label, Planeta Manga...
    (5, 'character', 'Character'),
    (6, 'genre', 'Genre'),
    (7, 'age', 'Age');

CREATE TABLE tags (
    id       INTEGER PRIMARY KEY,
    group_id INTEGER NOT NULL REFERENCES tag_groups (id),
    name     TEXT    NOT NULL COLLATE NOCASE,
    UNIQUE (group_id, name)
);

CREATE TABLE product_tags (
    product_id INTEGER NOT NULL REFERENCES products (id) ON DELETE CASCADE,
    tag_id     INTEGER NOT NULL REFERENCES tags (id) ON DELETE CASCADE,
    PRIMARY KEY (product_id, tag_id)
) WITHOUT ROWID;
CREATE INDEX product_tags_tag ON product_tags (tag_id);

-- 3. Authors with roles. 'author' is the general role, for when the exact one isn't known.
CREATE TABLE contributors (
    id   INTEGER PRIMARY KEY,
    name TEXT    NOT NULL UNIQUE COLLATE NOCASE
);

CREATE TABLE product_contributors (
    product_id     INTEGER NOT NULL REFERENCES products (id) ON DELETE CASCADE,
    contributor_id INTEGER NOT NULL REFERENCES contributors (id),
    role           TEXT    NOT NULL DEFAULT 'author'
                   CHECK (role IN ('author', 'writer', 'artist', 'colorist', 'cover', 'translator', 'other')),
    position       INTEGER NOT NULL,      -- order on the cover
    PRIMARY KEY (product_id, contributor_id, role)
) WITHOUT ROWID;
CREATE INDEX product_contributors_contributor ON product_contributors (contributor_id);
