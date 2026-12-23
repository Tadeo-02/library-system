-- Merch categories are never deleted: one that isn't used any more is made inactive (catalog rule 23). It stays on
-- the products that have it, but new ones can't take it. Only categories use this today.
ALTER TABLE tags ADD COLUMN active INTEGER NOT NULL DEFAULT 1 CHECK (active IN (0, 1));
