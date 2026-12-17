-- Names the app shows come from here, and the app is in Spanish now.
UPDATE tag_groups SET name = CASE key
    WHEN 'type'      THEN 'Tipo'
    WHEN 'origin'    THEN 'Origen'
    WHEN 'brand'     THEN 'Marca'
    WHEN 'line'      THEN 'Línea'
    WHEN 'character' THEN 'Personaje'
    WHEN 'genre'     THEN 'Género'
    WHEN 'age'       THEN 'Edad'
    ELSE name
END;
UPDATE stock_movements SET note = 'venta anulada' WHERE reason = 'return' AND note = 'sale voided';
