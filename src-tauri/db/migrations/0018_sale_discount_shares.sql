-- Each line's part of the sale's discount, as it was shared when the sale was made (sales rule 23): a return gives
-- back that, whatever changed in the product since. NULL: a sale from before, shared by the old way (largest lines
-- first).
ALTER TABLE sale_items ADD COLUMN sale_discount_share_cents INTEGER CHECK (sale_discount_share_cents >= 0);
