-- Exchanging products (sales rules 31 to 34): a return and a sale, saved together. The sale points at the return
-- that paid for part of it.
ALTER TABLE sales ADD COLUMN exchange_return_id INTEGER REFERENCES sale_returns (id);
