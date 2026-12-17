-- Stock rules 12 and 13: a purchase carries what was paid for it, as the total in cents. Older purchases, and
-- every other movement, have none.
ALTER TABLE stock_movements ADD COLUMN cost_cents INTEGER CHECK (cost_cents IS NULL OR cost_cents >= 0);
