# Manual del local

Cómo se usa la app en el día a día. Para instalarla: [instalar-windows.md](instalar-windows.md). Si se rompe la PC:
[continuidad.md](continuidad.md).

## Merch: código interno y etiquetas

- Cada artículo tiene un **código interno**: un número corto que no se repite. Se escribe a mano en **Vender** o
  en la búsqueda para encontrarlo.
- Al cargar un artículo que ya tiene etiqueta del sistema viejo, escribir ese número en **Código interno**. Si
  el campo queda vacío, la app da el número siguiente. Lleva 6 números como mucho, y los ceros de adelante se
  quitan: `045213` queda `45213`, y así se busca.
- Si el número ya lo tiene otro producto, la app avisa y no guarda. Elegir otro.
- La app no imprime etiquetas. Escribir el código interno a mano en una etiqueta y pegarla en el artículo. Solo el
  código: sin título ni precio.
- **Talles y colores:** cada talle es un artículo propio, con su código. En **Catálogo**, abrir el artículo y usar
  **Agregar talles** (por ejemplo `M, L, XL`). Cada talle nuevo lleva su propia etiqueta.

## Categorías del merch

- En **Catálogo**, el botón **Categorías** muestra la lista para agregar, renombrar o dar de baja.
- **Renombrar** cambia el nombre en todos los productos de esa categoría.
- **Dar de baja** no borra nada: la categoría no se puede elegir para productos nuevos, y los que ya la tienen se
  siguen vendiendo igual. **Activar** la vuelve a dejar como antes.

## Descuentos

- En **Vender**, el descuento se escribe en porcentaje: `10` es 10 %. Hay una casilla en cada producto y otra para toda
  la venta.
- Para descontar un monto en pesos, cambiar el **%** de al lado por **$**.
- Un libro o cómic lleva hasta 10 % en total. Si se pasa, la app avisa y no guarda la venta.

## Cambiar un producto por otro

- En **Ventas**, buscar la venta (elegir el día) y tocar **Cambiar**. Elegir qué trae el cliente y buscar lo que se
  lleva.
- Lo que trae vale lo que pagó, con sus descuentos. Lo que se lleva va al precio de hoy.
- La app dice cuánto cobrar o cuánto devolver. Si hay que cobrar, elegir el medio de pago.
- Una compra pagada en la web no se cambia así: hacer la devolución y después una venta.

## Devolver algo dañado

- En **Ventas**, tocar **Devolver**, elegir cuántas unidades y marcar **Está dañado**. La plata vuelve igual, pero el
  producto no vuelve a la venta: queda como pérdida.
- Si se marcó por error, ir a **Historial** (`F6`), buscar la pérdida "Devuelto dañado" y tocar **Deshacer**. El
  producto vuelve al stock y la plata devuelta no cambia.
- Si de varias unidades iguales solo alguna está dañada, hacer dos devoluciones.

## Ver las ventas por mes y los más vendidos

- En **Reportes** (`F8`) está lo vendido cada mes del año. Con las flechas se cambia de año.
- El total ya tiene restadas las devoluciones: cada una resta en el mes en que se hizo.
- Un mes pasado puede cambiar si se anula una venta de ese mes o se carga una feria vieja.
- Para ver **los más vendidos**, tocar un mes o el total del año. Salen los 50 productos con más unidades vendidas, con
  la plata que dejaron y el stock que queda. Se puede ver solo libros, cómics o merch.
- Cada talle y cada tapa variante va por separado.

## Desactivar un producto

- En **Catálogo**, abrir el producto y tocar **Desactivar**. No se borra nada: deja de aparecer en Vender, en la
  búsqueda y en Precios, y conserva su código, su stock y su historial.
- Si todavía tiene stock, la app avisa cuántas unidades son y pide confirmar.
- Para volver a venderlo: en Catálogo marcar **Ver desactivados**, abrirlo y tocar **Reactivar**.
- Si se carga un talle de merch que estaba desactivado (mismo título y talle), la app reactiva ese en vez de crear
  otro, y lo avisa. Conserva su código interno, así que sirve la etiqueta vieja. El stock inicial escrito se suma al
  que tenía.

## Costo y recargo

- En la ficha de cada producto se puede escribir su **costo**. Al lado, la app muestra el **recargo**: cuánto
  más que el costo es el precio (costo $ 1.000 y precio $ 1.600: "Recargo 60 %").
- Vacío quiere decir "sin costo". El costo de una compra cargada en Stock no cambia este costo.
- El costo solo se ve en la ficha, nunca en las listas, porque un cliente puede ver la pantalla.
- El precio siempre se escribe a mano. En libros y cómics es el precio de tapa de la editorial.

## Importar la lista de precios de una editorial

- En **Precios** (`F3`), tocar **Importar lista de una editorial** y elegir el Excel o CSV que mandó la editorial.
- La app busca sola las columnas del código (ISBN) y del precio nuevo, y muestra el precio actual y el nuevo de cada
  producto. Se puede destildar alguno.
- Arriba dice qué columnas usó. Si eligió mal, **Cambiar columnas**, elegir las correctas y **Ver cambios**.
- **Aplicar** cambia todos juntos. Si fue un error, se deshace en **Historial** (`F6`).
- Abajo queda la lista **Para cargar a mano**: lo que no está en el catálogo, no se pudo leer o viene con
  precio $ 0 (el producto conserva el que tenía). Cargarlo desde **Catálogo**.
