-- A discount per line of a sale (sales rule 9), for the whole line, in cents. `line_total_cents` is already less it.
ALTER TABLE sale_items ADD COLUMN discount_cents INTEGER NOT NULL DEFAULT 0 CHECK (discount_cents >= 0);
