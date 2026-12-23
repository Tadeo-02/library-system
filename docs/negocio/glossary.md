# Glossary

| Term (code)                     | On screen             | Meaning                                                                                                        |
| ------------------------------- | --------------------- | -------------------------------------------------------------------------------------------------------------- |
| product (`products`)            | Producto              | One sellable item with its own stock and price. Each size or color is its own product.                         |
| kind `book` / `comic` / `other` | Libro / Cómic / Merch | The class of a product. `other` is merch: cups, T-shirts, toys.                                                |
| category (tag group `category`) | Categoría             | Merch type: Taza, Remera, Juguete, Figura, Póster, Otro… The shop can add, rename or deactivate them.          |
| internal code (`sku`)           | Código interno        | A short number per product, never repeated. Merch's only code; books have an ISBN too.                         |
| inactive product (`active = 0`) | Desactivado           | Hidden from sale and search, never deleted. Can be made active again (catalog rules 27 to 30).                 |
| tag, tag group                  | Etiqueta              | Fixed groups: Tipo, Origen, Marca, Línea, Personaje, Género, Edad, Categoría.                                  |
| contributor                     | Autor                 | A person with a role on a product: writer, artist, colorist, cover…                                            |
| variant                         | Variante, Talle       | Variant cover, or size/color for merch (catalog rules 16 to 21).                                               |
| preorder (`is_preorder`)        | Preventa              | Sold and prepaid on the website before it arrives. See [stock.md](stock.md).                                   |
| payment method `web`            | Web (ya pagado)       | A preorder paid on the website, sold at pickup. Not drawer money.                                              |
| sale, sale item                 | Venta                 | A completed checkout and its lines. Lines keep the title and price of that moment.                             |
| exchange                        | Cambio                | Products of a sale brought back and others taken, in one step: a return and a new sale (sales rules 31 to 34). |
| voided sale                     | Venta anulada         | A sale cancelled later. Its stock comes back.                                                                  |
| stock movement                  | Movimiento            | One change to a product's stock, with a reason.                                                                |
| price change batch              | Cambio de precios     | One bulk price change: many products, one rule.                                                                |
| backup                          | Copia                 | A copy of the database file.                                                                                   |
| local mode / online mode        | Local / En línea      | Local: one PC with its own data. Online: the PC works with the server (0009).                                  |
| queue (`outbox`)                | Ventas por enviar     | Sales made without a connection, waiting to reach the server.                                                  |
| sync                            | Sincronizar           | Send the queue to the server and bring back what changed.                                                      |
| automatic adjustment            | Ajuste automático     | Stock the app adds when a sale arrives short. See [stock.md](stock.md) rule 10.                                |
