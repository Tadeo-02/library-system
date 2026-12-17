-- A second payment method in one sale (sales rule 10). `payment_method` paid the rest: the total less
-- `second_payment_cents`. Both columns are set, or neither.
ALTER TABLE sales ADD COLUMN second_payment_method TEXT
    CHECK (second_payment_method IN ('cash', 'card', 'transfer', 'other') AND second_payment_method <> payment_method);
ALTER TABLE sales ADD COLUMN second_payment_cents INTEGER
    CHECK ((second_payment_cents IS NULL) = (second_payment_method IS NULL)
           AND (second_payment_cents IS NULL OR (second_payment_cents > 0 AND second_payment_cents < total_cents)));
