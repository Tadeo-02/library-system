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
única conexión a SQLite y las funciones del crate `library-db` (`src-tauri/db/`), que guardan todo en transacciones.

### Un solo punto de entrada

Los comandos pasan por una función `handle(nombre, datos)` (`src-tauri/db/src/handle.rs`, hecho en la PR 1). Las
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
- Una venta de la cola no tiene número propio: recibe su número de venta cuando llega al servidor. Mientras tanto
  se ve como "Por enviar", con hora, productos y total. Si los comprobantes (HU-04) piden un número antes, se
  agrega ahí. (Dueño, 2026-12-16.)

### Sincronizar

Cada pocos segundos, y al volver la conexión:

1. **Mandar la cola**, en orden. Cada venta lleva un `request_id` (UUID). El servidor la guarda una sola vez: si
   llega repetida, devuelve la que ya tenía. Cuando responde, la venta sale de la cola.
2. **Bajar cambios.** Cada fila del servidor tiene un número de cambio que sube con cada escritura. La PC pide "todo
   desde el número N" y lo aplica en su copia, en una transacción. Las filas ya vienen calculadas: al aplicarlas,
   los triggers de la PC (stock y precios) no deben volver a correr, o el stock y el historial de precios se
   duplican.

Si una venta llega al servidor con stock corto, el servidor agrega primero el ajuste de la regla 10 de stock y
después guarda la venta. Nunca rechaza una venta hecha sin conexión.

### El servidor

Hecho en la PR 3: `library-server` (`src-tauri/server/`). Usa las mismas funciones del crate `library-db`
(`src-tauri/db/`, hecho en la PR 2), así las reglas viven en un solo lugar. Los detalles están en
`server/src/lib.rs`.

- `POST /api/<comando>` con los datos en JSON. Responde lo mismo que hoy responde el comando. `create_sale` no: en
  modo En línea las ventas van por la cola.
- `POST /api/send_sale`: una venta de la cola, con los títulos, precios y hora de la PC (reglas 16, 26 y 27 de
  ventas). Si responde 422, es una "venta con problema": no sirve reintentarla.
- `GET /api/changes?since=N` para bajar cambios. Cada cambio trae la fila como está ahora, o `null` si se borró.
  `product_tags` y `product_contributors` traen la lista entera de ese producto, para reemplazarla. Si `more` es
  `true`, hay que seguir pidiendo; la PC aplica todas las páginas en una transacción.
- Cada respuesta de cambios trae un `epoch`. Un servidor nuevo, armado desde la copia de una PC, tiene otro: la PC
  que lo ve baja todo de cero.
- `GET /api/devices`: las PCs emparejadas y cuándo sincronizó cada una (regla 14 de stock).
- Emparejar (dueño, 2026-12-16): quien administra el servidor corre `library-server pair-code` y recibe un código
  de un solo uso, válido 15 minutos. La PC lo escribe en Conexión y recibe un token. El servidor guarda solo el
  hash. Con 5 códigos incorrectos seguidos se anulan todos. `library-server unpair` le saca el acceso a una PC.
- El servidor habla HTTP común. En internet va siempre detrás de HTTPS (PR 5): los datos viajan por internet.
- La PC manda su versión en cada pedido. Si no coincide, el servidor responde 426 y la PC avisa "Actualizar la
  app". La cola espera: no se pierde nada.
- Una sola conexión a SQLite, con un candado: atiende los pedidos de a uno, así dos escrituras nunca chocan.
  Con dos PCs sobra. (Dueño, 2026-12-16.)

Dónde se aloja y qué base usa el servidor está sin decidir (ver [preguntas abiertas](negocio/open-questions.md)).
Lo más simple es SQLite también en el servidor, así el código es el mismo.

### En la PC (PR 4)

Hecho en la PR 4: `src-tauri/src/online.rs`, `db/src/outbox.rs` (la cola) y `db/src/mirror.rs` (la copia).

- El modo, el servidor y el token viven en `online.json`, junto a la base, y no en la base: restaurar una copia no
  cambia el modo. Las tablas `local_outbox` y `local_sync` son de cada PC y nunca viajan.
- **Emparejar** deja la PC en modo Local. **Pasar a En línea** hace una copia de seguridad y reemplaza los datos
  de la PC por los del servidor. Si algo falla, la PC queda en Local como estaba.
- **Volver a modo Local** solo se puede con la cola vacía, así ninguna venta queda sin enviar. La copia pasa a
  ser los datos propios de la PC.
- La PC sincroniza cada 5 segundos, y enseguida después de una venta. Nunca espera a internet con la base
  bloqueada: buscar y vender no se frenan.
- Si los cambios bajados no entran en la copia (por ejemplo, dos productos que se cambiaron el código entre sí),
  la PC baja todo de cero.
- Si el servidor es otro (`epoch` distinto), la PC vuelve a mandar sus ventas confirmadas de los últimos 30 días
  y baja todo de cero.
- Si bajar todo falla, la PC espera un minuto antes de probar de nuevo, así no frena el mostrador.
- **Un cambio nunca se hace dos veces.** Cada cambio que no es una venta lleva un identificador propio
  (`x-request-id`). El servidor guarda su respuesta 7 días: si el mismo cambio llega otra vez, devuelve esa
  respuesta y no lo repite. Si la respuesta se pierde, la PC lo reintenta sola hasta 3 veces, con 15 segundos de
  espera cada una. Si igual no hay respuesta, avisa: "Se cortó la conexión y no se sabe si el cambio llegó al
  servidor. Cuando vuelva internet, revisarlo antes de hacerlo de nuevo." Es el único caso en que la regla 15 de
  ventas ("sin conexión no se guarda nada") no se puede asegurar: el cambio salió de la PC antes del corte.

### Qué ve cada PC

- Un aviso chico arriba: "Sin conexión · 3 ventas por enviar". Vender nunca se frena.
- Si se intenta algo que necesita conexión: "Sin conexión. Esto se puede hacer cuando vuelva internet."
- **Conexión:** modo, dirección del servidor, emparejar, estado y la última sincronización.

### Copias de seguridad

- El servidor hace las suyas.
- Cada PC sigue haciendo las de hoy, al abrir y cada 2 horas, sin pendrive (decisión 0011). Su copia tiene
  todos los datos, así que sirve de segundo respaldo.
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
y `outbox` (PR 4) son migraciones nuevas, cada una con su entrada en `MIGRATIONS` (`src-tauri/db/src/lib.rs`).

En el servidor (PR 3), "el stock nunca baja de cero" lo cuida el código, no la base de datos. Todas las
escrituras pasan por las funciones de `db/`, y el servidor las hace de a una (ver "El servidor").

| PR                         | Qué                                                                                           | Tamaño  |
| -------------------------- | --------------------------------------------------------------------------------------------- | ------- |
| 1. Punto de entrada único  | `handle(nombre, datos)`, `api.ts` pasa por ahí, `sales.request_id`. Todo funciona igual.      | Mediano |
| 2. `db/` como crate aparte | Las reglas en un crate que después usa el servidor. Sin cambios de comportamiento.            | Chico   |
| 3. Servidor                | Endpoints, emparejar, tokens, versión, número de cambio, ajuste automático. Con tests. Hecho. | Grande  |
| 4. Modo En línea en la PC  | Ajuste de modo, `outbox`, sincronizar, pantalla Conexión, avisos. Apagado por defecto. Hecho. | Grande  |
| 5. Prender                 | Elegir dónde alojar, HTTPS, guía de instalación, prueba en el local. Cuando haya servidor.    | Mediano |
