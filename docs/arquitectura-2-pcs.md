# Dos PCs con el mismo stock

Diseño para HU-32. Todavía no está hecho.

El local tiene dos PCs: una en la caja y otra en el fondo. Tienen que usar los mismos productos, stock, precios y
ventas.

## La decisión

**La PC del fondo es la principal.** Guarda los datos y responde a la otra por la red del local. **La PC de caja es
cliente.** No guarda datos propios: todo se lo pide a la principal.

Es la misma app en las dos PCs. Lo que cambia es el modo, que se elige una sola vez en la pantalla nueva
**Conexión**.

Qué implica que la principal sea la del fondo: **si la PC del fondo está apagada o sin red, la caja no puede
vender.** Hay que prenderla antes de abrir el local. Si eso pasa seguido, ver "Más adelante".

## Opciones descartadas

| Opción                                                   | Por qué no                                                                                                                           |
| -------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------ |
| Compartir el archivo `library.db` por una carpeta de red | SQLite no funciona bien en carpetas de red: el modo WAL no anda y los datos se pueden dañar.                                         |
| Una base de datos en internet                            | Necesita internet todo el día y un pago mensual. La app está pensada para funcionar sin internet.                                    |
| Cada PC con su copia, y que se sincronicen               | Muy complejo. Las dos podrían vender el último ejemplar de un libro al mismo tiempo, y después hay que resolver el conflicto a mano. |

## Cómo funciona

### Qué hay hoy

La pantalla llama a `api.ts`, que llama a uno de los 29 comandos de Rust (`src-tauri/src/commands.rs`). Cada comando
usa la única conexión a SQLite y las funciones de `src-tauri/src/db/`, que ya guardan todo en transacciones.

### Qué cambia

1. **Un solo punto de entrada.** Los comandos pasan a ser una función `handle(nombre, datos)` que usa la base de
   datos. `api.ts` sigue igual para las pantallas: por dentro llama siempre a `handle`.
2. **En la principal**, `handle` usa la base de datos como hoy. Además, un servidor HTTP chico escucha en la red del
   local, recibe `POST /api/<comando>` con los datos en JSON y llama a la misma `handle`.
3. **En la caja**, `handle` no abre ninguna base de datos: manda el pedido a la principal y devuelve su respuesta.

Las pantallas no cambian. Un error de la principal ("solo hay 3 en stock") llega a la caja igual que hoy.

**Librerías:** `tiny_http` para el servidor y `ureq` (sin TLS) para el cliente. Son chicas y sin `async`, como el resto
del código. Suman poco al programa, que hoy pesa unos 5 MB.

### Encontrar a la principal

1. La caja manda un mensaje UDP de broadcast a la red ("¿quién es la principal?") y la principal contesta con su
   dirección. Así no hace falta fijar la IP en el router.
2. La caja guarda la última dirección que funcionó y la prueba primero.
3. Si el broadcast no llega (algunos routers wifi lo bloquean), se puede escribir la IP a mano en **Conexión**.

### Emparejar

1. En la principal, **Conexión** muestra un código de 6 números que cambia cada 5 minutos.
2. En la caja se escribe ese código una sola vez.
3. La principal le da a la caja un token largo al azar. La caja lo guarda y lo manda en cada pedido. La principal
   guarda solo el hash.
4. Desde **Conexión** en la principal se puede quitar una caja emparejada.

El servidor solo acepta direcciones de la red local. Los pedidos van sin cifrar: alguien conectado al wifi del local
podría leerlos. Por eso el wifi tiene que tener contraseña, y conviene usar cable. Cifrar (TLS con certificado propio)
queda para más adelante si hace falta.

### Firewall de Windows

La primera vez que la principal abre el servidor, Windows pregunta si la app puede usar la red. **Hace falta un
usuario administrador una vez** y marcar "Redes privadas". Va en la guía de instalación. La caja no necesita nada.

### Ventas a la vez y pedidos repetidos

- La principal usa una sola conexión a SQLite con un candado: hace un cambio por vez. Cada venta ya revisa el stock
  dentro de su transacción. Si las dos PCs venden el último ejemplar, una venta sale y la otra recibe "solo hay 0 en
  stock".
- Si la red se corta justo después de que la principal guardó una venta, la caja no sabe si salió y puede
  reintentarla. Para no cobrar dos veces, la caja manda con cada venta un número único (UUID). Una migración nueva
  agrega `sales.request_id UNIQUE`. Si llega repetido, la principal devuelve la venta que ya guardó.
- El precio que cuenta es el de la principal al completar la venta. Si cambió desde que se escaneó el producto, la
  caja muestra el total nuevo y lo avisa.

### Qué ve cada PC

- **La caja sin conexión:** un aviso fijo arriba, "Sin conexión con la PC del fondo", y un botón **Reintentar**. No
  guarda nada a medias. Espera 3 segundos como máximo por pedido.
- **Datos al día:** cada pantalla carga los datos al abrirse, y Vender busca el producto en la principal en cada
  escaneo. Más adelante se puede avisar a la otra PC cuando algo cambia.
- **Copias** (`F5`): solo en la principal. En la caja dice "Las copias se hacen en la PC del fondo".

### Copias de seguridad

Las hace la principal, como hoy: al abrirla, cada 2 horas y al pendrive. La caja no tiene datos que copiar. Restaurar
solo se puede en la principal, y mientras restaura no atiende a la caja.

### Versiones y actualizaciones

- La caja manda su versión en cada pedido. Si no coincide con la de la principal, la caja dice "Actualizar las dos PCs
  a la misma versión" y no hace nada.
- Para actualizar: cerrar la app en las dos PCs, **instalar primero en la principal** y abrirla (si hace falta, cambia
  la base de datos y antes guarda una copia). Después, en la caja.

## Pruebas

- **Tests de Rust:** un servidor en `127.0.0.1` con una base en memoria y un cliente real. Casos: una venta, un error
  que llega igual, token incorrecto, versión distinta, venta repetida con el mismo `request_id`, dos clientes vendiendo
  el último ejemplar a la vez.
- **CI en Windows:** principal y caja en la misma máquina, una venta de punta a punta.
- **En el local:** las dos PCs de verdad. Apagar el wifi en medio de una venta, apagar la principal, actualizar.

## Trabajo, en 4 PRs

| PR                          | Qué                                                                                                  | Tamaño  |
| --------------------------- | ---------------------------------------------------------------------------------------------------- | ------- |
| 1. Punto de entrada único   | `handle(nombre, datos)`, `api.ts` pasa por ahí, `sales.request_id`. La app funciona igual que hoy.   | Mediano |
| 2. Servidor en la principal | Servidor HTTP, código de emparejamiento, tokens, versión, respuesta al broadcast, pantalla Conexión. | Mediano |
| 3. Caja cliente             | Buscar y emparejar, mandar los pedidos, aviso sin conexión, Copias oculta.                           | Mediano |
| 4. Windows y guía           | Firewall, guía de instalación para dos PCs, prueba en CI y en el local.                              | Chico   |

La PR 1 se puede hacer ya: no cambia nada para el local y deja todo listo.

## Antes de empezar, preguntar al local

1. ¿La PC del fondo también vende, o solo catálogo, precios y stock?
2. ¿Están conectadas por cable o por wifi? ¿El wifi tiene contraseña?
3. ¿La PC del fondo queda prendida todo el horario del local?
4. ¿Las dos tienen Windows 10 u 11?

## Más adelante

- **Vender con la principal apagada:** la caja guarda las ventas y las manda cuando vuelve la conexión. Puede vender
  algo que ya no hay. Se hace solo si el apagado pasa seguido.
- **Aviso al instante** cuando la otra PC cambia algo.
- **Cifrado** de los pedidos en la red.
