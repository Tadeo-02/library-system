# Merchandising

Plan para vender tazas, remeras, juguetes y otros artículos que no son libros ni cómics. HU-33, HU-34, HU-35 y HU-37 están hechas. HU-36 no se hace.

Es una venta secundaria del local, con su propia sección en la app. Se vende en la misma pantalla **Vender** y con el
mismo stock, copias e historial que el resto.

## Qué ya funciona

- Clase **Merch**, con **Categoría** obligatoria (la lista se puede ampliar), **Marca** y **Personaje** (HU-33).
- **Categorías:** en Catálogo se agregan, se renombran y se dan de baja. No se borran (catálogo reglas 15 y 23 a 26).
- Ficha corta: título, precio, stock, código interno, variante y etiquetas.
- **Código interno** para todo producto: un número corto que la app asigna sola al cargarlo, o el que ya tenía en
  el sistema viejo (HU-35). Se escribe a mano para buscar y cobrar. El merch no tiene ISBN ni código de barras.
- **Etiquetas:** el local escribe el código interno a mano en una etiqueta pegada. La app no imprime etiquetas
  (catálogo regla 22).
- El merch no puede ser preventa, y un libro o cómic no puede pasar a merch.
- **Talles y colores** (HU-34): cada talle es un producto propio. El botón **Agregar talles** crea varios de una
  vez desde un artículo. Reglas: catálogo 16 a 21.
- **Costo y recargo** (HU-37): la ficha guarda el costo y muestra el recargo sobre el costo. El precio se pone a
  mano: no hay modo "costo + %" (precios reglas 11 a 15).

## Qué falta

| Falta | Por qué importa                                                                                            |
| ----- | ---------------------------------------------------------------------------------------------------------- |
| IVA   | Los libros están exentos y el merch paga 21 %. Importa si la app factura (HU-04). Lo confirma el contador. |

## Cómo se haría

- **Clase Merch:** es la clase `other` de siempre, que en pantalla ahora se llama **Merch**. No hace falta mover datos.
  Es la base de la sección: filtro propio en Catálogo y Precios.
- **Categoría** como un grupo de etiquetas nuevo, **Categoría**, con taza, remera, juguete, figura, póster, otro. No
  hace falta una tabla nueva y ya funciona con los filtros.
- **Ficha según la clase:** para merch muestra solo título, categoría, marca, personaje, talle o color, código,
  costo, precio y stock.
- **Talles y colores:** cada combinación es un producto propio, con su stock y su código, y el talle o color en el
  campo `variant`, que ya existe. Un botón **Agregar talles** crea varios de una vez desde uno ("Remera Batman" →
  S, M, L, XL). En las listas se ven juntos.

Reglas que no cambian: plata en centavos enteros, el stock solo cambia por movimientos, la ficha y las pantallas
siguen planas y livianas.

## Historias y orden

| Orden | Historia | Qué                                                   | Tamaño  |
| ----- | -------- | ----------------------------------------------------- | ------- |
| 1     | HU-33    | Sección Merch: clase propia, categoría y ficha simple | Mediano |
| 2     | HU-34    | Talles y colores                                      | Mediano |
| 3     | HU-35    | Código interno, también el del sistema viejo          | Chico   |
| 4     | HU-36    | No se hace: el local no quiere las ventas separadas   | —       |
| 5     | HU-37    | Costo y recargo en la ficha                           | Chico   |

HU-33 sirve sola y se puede hacer ya. El resto depende de las respuestas del local (`docs/preguntas-local.md`, sección Merch).

## Fuera de este plan

- Consignación (pagar al proveedor solo lo vendido): se ve después si el local lo usa.
- Compras a proveedores: es HU-17.
- Facturación con IVA por producto: es HU-04.
