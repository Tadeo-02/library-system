-- A new kind of bulk price change, `import`: the prices of a publisher's list read from a file (prices rules 16 to
-- 22). Each product takes its own price from the list, so `value` means nothing for it. A CHECK can't be changed in
-- place, so `price_change_batches` is rebuilt with the same ids. Copying rows fires no trigger.

CREATE TABLE price_change_batches_new (
    id         INTEGER PRIMARY KEY,
    mode       TEXT    NOT NULL CHECK (mode IN ('set', 'amount', 'percent', 'import')),
    value      INTEGER NOT NULL,          -- cents for set/amount, basis points for percent (1000 = 10%), 0 for import
    note       TEXT,
    created_at TEXT    NOT NULL DEFAULT (datetime('now')),
    undoes     INTEGER REFERENCES price_change_batches (id)
);

INSERT INTO price_change_batches_new (id, mode, value, note, created_at, undoes)
SELECT id, mode, value, note, created_at, undoes FROM price_change_batches;

DROP TABLE price_change_batches;
ALTER TABLE price_change_batches_new RENAME TO price_change_batches;
