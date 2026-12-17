-- Undoing is a new change that points to the one it undoes. Nothing is deleted.
ALTER TABLE price_change_batches ADD COLUMN undoes INTEGER REFERENCES price_change_batches (id);
ALTER TABLE stock_movements ADD COLUMN undoes INTEGER REFERENCES stock_movements (id);

CREATE INDEX price_changes_batch    ON price_changes (batch_id);
CREATE INDEX stock_movements_undoes ON stock_movements (undoes);
