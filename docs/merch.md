# Merchandising

Plan para vender tazas, remeras, juguetes y otros artículos que no son libros ni cómics. HU-33 está hecha; el resto, todavía no.

Es una venta secundaria del local, con su propia sección en la app. Se vende en la misma pantalla **Vender** y con el
mismo stock, copias e historial que el resto.

## Qué ya funciona

- Un producto puede ser de clase **Otro**. Se busca, se vende, tiene stock y precio como cualquier otro.
- Las etiquetas sirven para merch: **Marca** (DC, Marvel), **Personaje** (Batman) y **Tipo**.
- La base de datos ya tiene lugar para un **código interno** (`sku`) y el **costo** (`cost_cents`), pero ninguna
  pantalla los usa todavía.

## Qué falta

| Falta                       | Por qué importa                                                                                            |
| --------------------------- | ---------------------------------------------------------------------------------------------------------- |
| Ficha simple para merch     | La ficha pide ISBN, serie, tomo y páginas. Para una taza sobra todo eso y hace lento cargar.               |
| Categoría                   | Taza, remera, juguete, figura, póster… "Otro" no alcanza para buscar ni para ver ventas.                   |
| Talles y colores            | Una remera en S, M y L son tres stocks distintos. Hay que cargarlas rápido y verlas juntas.                |
| Códigos propios y etiquetas | Mucho merch no trae código. Sin código, en caja hay que buscarlo a mano.                                   |
| Costo y margen              | El merch se suele poner a precio desde el costo. Sirve también para saber cuánto deja.                     |
| Ventas separadas            | Para saber cuánto vende el merch, aparte de libros y cómics.                                               |
| IVA                         | Los libros están exentos y el merch paga 21 %. Importa si la app factura (HU-04). Lo confirma el contador. |

## Cómo se haría

- **Clase Merch:** es la clase `other` de siempre, que en pantalla ahora se llama **Merch**. No hace falta mover datos.
  Es la base de la sección: filtro propio en Catálogo y Precios, y ventas separadas.
- **Categoría** como un grupo de etiquetas nuevo, **Categoría**, con taza, remera, juguete, figura, póster, otro. No
  hace falta una tabla nueva y ya funciona con los filtros.
- **Ficha según la clase:** para merch muestra solo título, categoría, marca, personaje, talle o color, código,
  costo, precio y stock.
- **Talles y colores:** cada combinación es un producto propio, con su stock y su código, y el talle o color en el
  campo `variant`, que ya existe. Un botón **Agregar talles** crea varios de una vez desde uno ("Remera Batman" →
  S, M, L, XL). En las listas se ven juntos.
- **Código interno:** si no trae código, la app genera uno corto al guardar (por ejemplo `M000123`). Se puede escanear
  como cualquier otro y se imprime en etiquetas.
- **Etiquetas:** una hoja A4 con etiquetas (título, precio, código de barras) para imprimir en una impresora común.
  Impresora de etiquetas, solo si el local tiene una.
- **Costo y margen:** costo en la ficha, y en **Precios** un modo nuevo: "precio = costo + %". Se puede ver el margen.
- **Ventas por clase:** en **Ventas** (`F4`), el total del día separado en libros, cómics y merch.

Reglas que no cambian: plata en centavos enteros, el stock solo cambia por movimientos, la ficha y las pantallas
siguen planas y livianas.

## Historias y orden

| Orden | Historia | Qué                                                   | Tamaño  |
| ----- | -------- | ----------------------------------------------------- | ------- |
| 1     | HU-33    | Sección Merch: clase propia, categoría y ficha simple | Mediano |
| 2     | HU-34    | Talles y colores                                      | Mediano |
| 3     | HU-35    | Código interno y etiquetas para imprimir              | Mediano |
| 4     | HU-36    | Ventas del día separadas por clase                    | Chico   |
| 5     | HU-37    | Costo, margen y precio desde el costo                 | Chico   |

HU-33 sirve sola y se puede hacer ya. El resto depende de las respuestas del local (`docs/preguntas-local.md`, 10 a 17).

## Fuera de este plan

- Consignación (pagar al proveedor solo lo vendido): se ve después si el local lo usa.
- Compras a proveedores: es HU-17.
- Facturación con IVA por producto: es HU-04.
