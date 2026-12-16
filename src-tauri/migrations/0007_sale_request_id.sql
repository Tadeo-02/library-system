-- Each sale can carry a unique id from the screen that made it. A sale sent twice (F12 pressed twice, or
-- later a retry after a lost connection) is saved once. Older sales have none.
ALTER TABLE sales ADD COLUMN request_id TEXT;
CREATE UNIQUE INDEX sales_request_id ON sales (request_id);
