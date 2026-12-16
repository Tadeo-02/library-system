# Instalar en Windows

## Qué hace falta

- Windows 10 u 11 de 64 bits. En Windows 7 u 8 no funciona.
- Internet la primera vez, solo si la PC no tiene WebView2. Windows 11 ya lo trae y casi todas las PC con Windows 10
  también. Después la app funciona sin internet. (Cuando haya dos PCs con la base en internet, la guía va a
  sumar cómo conectarlas.)
- No hace falta ser administrador.

## Instalar

1. Copiar a la PC el archivo `Library System_…_x64-setup.exe`, por ejemplo con un pendrive.
2. Abrirlo. Windows puede mostrar "Windows protegió su PC", porque el instalador no está firmado. Si el archivo viene
   de quien mantiene la app, apretar **Más información** y **Ejecutar de todas formas**.
3. Seguir los pasos. Al final se puede crear el acceso directo en el escritorio.
4. Abrir **Library System** desde el escritorio o el menú Inicio.

## Pasar los datos de otra PC

1. En la otra PC: **Copias** (`F5`), elegir el pendrive como segunda carpeta y **Hacer copia ahora**.
2. En esta PC: conectar el pendrive, **Copias** (`F5`) y elegir esa misma carpeta.
3. Buscar la copia que dice "solo en la segunda carpeta" y apretar **Restaurar**.

## Configurar las copias

Elegir un pendrive como segunda carpeta en **Copias**. La rutina completa está en [continuidad.md](continuidad.md).

## Actualizar

1. Cerrar la app.
2. Abrir el instalador nuevo y seguir los pasos. No hace falta desinstalar antes.
3. Si la versión nueva cambia la base de datos, la app guarda una copia antes, al abrirla.

Los datos quedan. Si aparece la opción de borrar los datos de la app, **no marcarla**.

## Dónde está cada cosa

| Qué      | Dónde                                          |
| -------- | ---------------------------------------------- |
| Programa | `%LOCALAPPDATA%\Library System`                |
| Datos    | `%APPDATA%\com.tadeo.librarysystem\library.db` |
| Copias   | `%APPDATA%\com.tadeo.librarysystem\backups`    |

## Si algo falla

- **No abre:** reiniciar la PC y probar de nuevo. Si sigue igual, instalar
  [WebView2](https://developer.microsoft.com/microsoft-edge/webview2) y después la app otra vez.
- **El antivirus lo borra:** pasa a veces con programas sin firma. Permitir el archivo en el antivirus e instalar de
  nuevo.
- **El lector no carga productos:** abrir **Vender** (`F1`) y hacer clic en "Escanear". El lector tiene que mandar
  Enter al final de cada código.
- **No encuentra el pendrive:** Windows puede darle otra letra (por ejemplo `E:` en vez de `D:`). Elegir la carpeta de
  nuevo en **Copias**.
