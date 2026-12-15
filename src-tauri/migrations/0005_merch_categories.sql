-- Merch (kind 'other') gets a category, as a tag group of its own.
INSERT INTO tag_groups (id, key, name) VALUES (8, 'category', 'Categoría');
INSERT INTO tags (group_id, name) VALUES
    (8, 'Taza'), (8, 'Remera'), (8, 'Juguete'), (8, 'Figura'), (8, 'Póster'), (8, 'Otro');
