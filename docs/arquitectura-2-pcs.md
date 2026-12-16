# Dos PCs con una base de datos en internet

Plan para la decisión [0009](decisiones/0009-online-database-offline-sales.md). Todavía no está hecho. Las
reglas están en [stock.md](negocio/stock.md) (10 a 14) y [sales.md](negocio/sales.md) (14 a 23).

## La idea

- Un servidor en internet guarda la base de datos que manda.
- Cada PC tiene una copia completa en su SQLite. Buscar, escanear y ver datos usan siempre la copia: nunca
  esperan a internet.
- Sin conexión, la PC solo vende. Las ventas esperan en una cola y salen cuando vuelve la conexión.
- La app tiene dos modos: **Local** (como hoy, por defecto) y **En línea**. Se elige una vez por PC en la pantalla
  nueva **Conexión**. El modo En línea se construye ahora y se prende cuando exista el servidor.

## Cómo funciona

### Qué hay hoy

La pantalla llama a `api.ts`, que llama a un comando de Rust (`src-tauri/src/commands.rs`). Cada comando usa la
única conexión a SQLite y las funciones de `src-tauri/src/db/`, que guardan todo en transacciones.

### Un solo punto de entrada

Los comandos pasan por una función `handle(nombre, datos)` (`src-tauri/src/db/handle.rs`, hecho en la PR 1). Las
pantallas no cambian. Las copias, los diálogos de carpetas y las planillas no pasan por `handle`: son de cada PC.

- **Modo Local:** `handle` usa la base local, como hoy.
- **Modo En línea:**
  - Las lecturas usan la copia local.
  - Una venta se guarda en la cola local (`outbox`) y vuelve enseguida.
  - Cualquier otro cambio va al servidor. Si no hay conexión, da error y no guarda nada.

### La copia local

En modo En línea, la copia es un espejo del servidor: mismas filas y mismos ids. La PC no escribe en esas tablas
por su cuenta, solo cuando baja cambios del servidor. Así no hay ids repetidos entre las dos PCs.

Las ventas de la cola viven aparte, en `outbox`, hasta que el servidor las confirma. Mientras tanto:

- El stock que se ve y se revisa es el de la copia menos lo que hay en la cola (regla 14 de ventas).
- Las ventas del día muestran también las de la cola, marcadas "Por enviar".

### Sincronizar

Cada pocos segundos, y al volver la conexión:

1. **Mandar la cola**, en orden. Cada venta lleva un `request_id` (UUID). El servidor la guarda una sola vez: si
   llega repetida, devuelve la que ya tenía. Cuando responde, la venta sale de la cola.
2. **Bajar cambios.** Cada fila del servidor tiene un número de cambio que sube con cada escritura. La PC pide "todo
   desde el número N" y lo aplica en su copia, en una transacción.

Si una venta llega al servidor con stock corto, el servidor agrega primero el ajuste de la regla 10 de stock y
después guarda la venta. Nunca rechaza una venta hecha sin conexión.

### El servidor

Propuesta de diseño. Se puede cambiar al elegir dónde alojarlo.

Un programa chico en Rust que usa las mismas funciones de `src-tauri/src/db/`, así las reglas viven en un solo
lugar. Para eso, `db/` pasa a ser un crate aparte que usan la app y el servidor.

- `POST /api/<comando>` con los datos en JSON. Responde lo mismo que hoy responde el comando.
- `GET /api/changes?since=N` para bajar cambios.
- Cada PC se empareja una vez y recibe un token. El servidor guarda solo el hash.
- Siempre HTTPS: los datos viajan por internet.
- La PC manda su versión en cada pedido. Si no coincide, la PC avisa "Actualizar la app". La cola espera: no se
  pierde nada.

Dónde se aloja y qué base usa el servidor está sin decidir (ver [preguntas abiertas](negocio/open-questions.md)).
Lo más simple es SQLite también en el servidor, así el código es el mismo.

### Qué ve cada PC

- Un aviso chico arriba: "Sin conexión · 3 ventas por enviar". Vender nunca se frena.
- Si se intenta algo que necesita conexión: "Sin conexión. Esto se puede hacer cuando vuelva internet."
- **Conexión:** modo, dirección del servidor, emparejar, estado y la última sincronización.

### Copias de seguridad

- El servidor hace las suyas.
- Cada PC sigue haciendo las de hoy (al abrir, cada 2 horas y al pendrive). Su copia tiene todos los datos, así
  que sirve de segundo respaldo.
- En modo En línea, restaurar se hace en el servidor y no en las PCs, porque la copia de cada PC se vuelve a
  bajar del servidor. (Dueño, 2026-12-16.)
- Si se pierde el servidor y sus copias, uno nuevo arranca desde la copia completa más nueva de una PC. Después
  las dos PCs mandan sus colas. (Dueño, 2026-12-16.)
- Para que eso no pierda ventas (propuesta técnica): una venta confirmada por el servidor queda en la cola de su
  PC, marcada "enviada", durante 30 días. Al armar el servidor nuevo, las dos PCs mandan otra vez todo lo de esos
  30 días; el `request_id` evita duplicados. Después las dos PCs bajan todo de cero, porque el número de cambio
  del servidor nuevo empieza de nuevo. Así no se pierde una venta que llegó al servidor pero que ninguna PC había
  bajado.

### Pasar de Local a En línea

Los datos de **una sola PC**, la que tiene los datos reales, pasan a ser los del servidor. La otra PC baja todo
del servidor y su archivo viejo queda guardado como copia, sin mezclarse. Así no chocan ids ni códigos internos.
(Dueño, 2026-12-16.)

### Velocidad

Prueba del 2026-12-16: una base nueva con las migraciones de hoy y 50.000 productos generados, y la consulta de
búsqueda de `products.rs` corrida con `sqlite3` en la PC de desarrollo. Tardó entre 7 y 17 ms. El cliente tiene unos
14.000. Hay que probarlo con la app en las PCs del local.

## Pruebas

- **Tests de Rust:** la cola, el `request_id` repetido, el ajuste automático de stock, bajar cambios, token
  incorrecto, versión distinta. Un servidor en `127.0.0.1` con una base en memoria y dos clientes reales.
- **Cortes:** cortar la red en medio de una venta, con ventas en la cola, y en medio de una bajada de cambios.
- **En el local:** las dos PCs de verdad, con internet y sin.

## Trabajo, en PRs

Las PRs 1 a 4 se pueden hacer ya: la app queda en modo Local y el local no nota nada. `sales.request_id` (PR 1)
y `outbox` (PR 4) son migraciones nuevas, cada una con su entrada en `MIGRATIONS` (`src-tauri/src/db/mod.rs`).

En el servidor (PR 3), "el stock nunca baja de cero" lo cuida el código, no la base de datos. Todas las
escrituras tienen que pasar por las funciones de `db/`, y usar transacciones `BEGIN IMMEDIATE` porque el servidor
atiende pedidos a la vez.

| PR                         | Qué                                                                                        | Tamaño  |
| -------------------------- | ------------------------------------------------------------------------------------------ | ------- |
| 1. Punto de entrada único  | `handle(nombre, datos)`, `api.ts` pasa por ahí, `sales.request_id`. Todo funciona igual.   | Mediano |
| 2. `db/` como crate aparte | Las reglas en un crate que después usa el servidor. Sin cambios de comportamiento.         | Chico   |
| 3. Servidor                | Endpoints, emparejar, tokens, versión, número de cambio, ajuste automático. Con tests.     | Grande  |
| 4. Modo En línea en la PC  | Ajuste de modo, `outbox`, sincronizar, pantalla Conexión, avisos. Apagado por defecto.     | Grande  |
| 5. Prender                 | Elegir dónde alojar, HTTPS, guía de instalación, prueba en el local. Cuando haya servidor. | Mediano |
