-- Every product gets an internal code: a number, given by the app, never typed. Products from before
-- get their own id, unless some product already uses that number.
UPDATE products
   SET sku = CAST(id AS TEXT)
 WHERE sku IS NULL
   AND NOT EXISTS (SELECT 1 FROM products other WHERE other.sku = CAST(products.id AS TEXT));

-- Any left without one take the next numbers after the highest code.
UPDATE products
   SET sku = CAST(base.n + todo.rn AS TEXT)
  FROM (SELECT id, ROW_NUMBER() OVER (ORDER BY id) AS rn FROM products WHERE sku IS NULL) AS todo,
       (SELECT COALESCE(MAX(CAST(sku AS INTEGER)), 0) AS n FROM products
         WHERE sku GLOB '[0-9]*' AND sku NOT GLOB '*[^0-9]*') AS base
 WHERE products.id = todo.id;
