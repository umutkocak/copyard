<div align="center">

<img src="../../crates/copyard/assets/app/copyard-256.png" width="112" alt="El logotipo de Copyard, un bolsillo de denim con clips dentro">

# Copyard

**Gestor de portapapeles para tu ordenador y tu móvil, con IA local, un servidor MCP y capturas de pantalla.**<br>
Gratuito y de código abierto, para Windows, macOS, Linux y Android.

<!-- badges -->
[![Versión](https://img.shields.io/github/v/release/umutkocak/copyard?style=for-the-badge&logo=github&label=version&color=2B5FD4)](https://github.com/umutkocak/copyard/releases/latest)
[![Licencia](https://img.shields.io/github/license/umutkocak/copyard?style=for-the-badge&logo=opensourceinitiative&logoColor=white&color=5B9A1F)](../../LICENSE)
[![Pruebas](https://img.shields.io/github/actions/workflow/status/umutkocak/copyard/ci.yml?branch=main&style=for-the-badge&logo=githubactions&logoColor=white&label=tests)](https://github.com/umutkocak/copyard/actions/workflows/ci.yml)
[![Sitio web](https://img.shields.io/badge/website-copyard-1E3F9A?style=for-the-badge&logo=googlechrome&logoColor=white)](https://umutkocak.github.io/copyard/)
[![Los pull requests son bienvenidos](https://img.shields.io/badge/PRs-welcome-F8694A?style=for-the-badge&logo=github)](../../CONTRIBUTING.md)

![Claude](https://img.shields.io/badge/Claude-F0D9B5?logo=claude&logoColor=D97757)
![Codex](https://img.shields.io/badge/Codex-10A37F)
![Cursor](https://img.shields.io/badge/Cursor-111111?logo=cursor&logoColor=white)
![MCP](https://img.shields.io/badge/MCP-5A4FCF?logo=modelcontextprotocol&logoColor=white)
![Rust](https://img.shields.io/badge/Rust-B7410E?logo=rust&logoColor=white)
![Windows](https://img.shields.io/badge/Windows-0078D4?logo=data:image/svg%2Bxml;base64,PHN2ZyB4bWxucz0iaHR0cDovL3d3dy53My5vcmcvMjAwMC9zdmciIHZpZXdCb3g9IjAgMCAyNCAyNCIgZmlsbD0iI2ZmZiI%2BPHBhdGggZD0iTTEgMWgxMC40djEwLjRIMXpNMTIuNiAxSDIzdjEwLjRIMTIuNnpNMSAxMi42aDEwLjRWMjNIMXpNMTIuNiAxMi42SDIzVjIzSDEyLjZ6Ii8%2BPC9zdmc%2B)
![macOS](https://img.shields.io/badge/macOS-555555?logo=apple&logoColor=white)
![Linux](https://img.shields.io/badge/Linux-F0B000?logo=linux&logoColor=black)
![Android](https://img.shields.io/badge/Android-3DDC84?logo=android&logoColor=black)
<!-- /badges -->

[<img src="../../docs/images/get-windows.svg" height="48" alt="Descargar para Windows">](https://github.com/umutkocak/copyard/releases/latest/download/Copyard-windows-x64-setup.exe)
[<img src="../../docs/images/get-macos.svg" height="48" alt="Descargar para macOS">](https://github.com/umutkocak/copyard/releases/latest/download/Copyard-macos-universal.dmg)
[<img src="../../docs/images/get-linux.svg" height="48" alt="Descargar para Linux">](#descargas)
[<img src="../../docs/images/get-android.svg" height="48" alt="Descargar para Android">](https://github.com/umutkocak/copyard/releases/latest/download/Copyard-android-arm64.apk)

🌐 [Sitio web](https://umutkocak.github.io/copyard/) · 📦 [Todas las descargas](#descargas) · ✨ [Novedades](../../CHANGELOG.md) · 🔒 [Privacidad](../../docs/privacy.md)

<!-- languages -->
[English](../../README.md) · [Deutsch](README.de.md) · **Español** · [Français](README.fr.md) · [Português](README.pt-BR.md) · [Türkçe](README.tr.md) · [简体中文](README.zh-CN.md)
<!-- /languages -->

<picture>
  <source media="(prefers-reduced-motion: reduce) and (prefers-color-scheme: dark)" srcset="../../docs/images/tour-dark-still.webp">
  <source media="(prefers-reduced-motion: reduce)" srcset="../../docs/images/tour-light-still.webp">
  <source media="(prefers-color-scheme: dark)" srcset="../../docs/images/tour-dark.webp">
  <img src="../../docs/images/tour-light.webp" width="900" alt="El panel de Copyard. Un clic mueve una receta copiada a la carpeta que sugiere Copyard. Después alguien escribe “links from yesterday” (enlaces de ayer) y la lista muestra dos enlaces.">
</picture>

</div>

Copyard es un gestor de portapapeles y una herramienta de capturas de pantalla gratuita y de código abierto para
Windows, macOS, Linux y Android. Guarda todo lo que copias y lo vuelve a encontrar cuando se lo describes. Una pequeña IA en
tu propio equipo sugiere carpetas para los clips nuevos, y Claude, Codex y Cursor pueden buscar en tus clips por MCP
si los dejas. No hay cuentas ni nube. Lo que copias en un dispositivo está en los demás un momento después.

Copia como siempre. Presiona <kbd>Ctrl</kbd>+<kbd>Shift</kbd>+<kbd>V</kbd>, o
<kbd>⌘</kbd>+<kbd>⇧</kbd>+<kbd>V</kbd> en Mac, elige un clip y Copyard lo pega en la app donde estabas. El panel
aparece unos 12 milisegundos después del atajo, también con 100 000 clips ([cómo se midió](#velocidad)). Copyard está
escrito en Rust y dibuja sus ventanas con la tarjeta gráfica, sin una vista web.

## Los mismos clips en todos tus dispositivos

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="../../docs/images/devices-dark.webp">
    <img src="../../docs/images/devices-light.webp" width="900" alt="Los clips de un ordenador y de un móvil, uno al lado del otro. Son los mismos: un enlace, algo de código, un color verde, la imagen de una puesta de sol y un mensaje.">
  </picture>
</p>

- **Copia en uno, pega en el otro.** Conecta tus ordenadores y tu teléfono Android una vez, con un código que escanear o
  un número que comparar. Lo que copias en uno está en los demás un momento después, con su carpeta, su fijado y su nombre.
- **Directo y cifrado.** Los dispositivos hablan entre sí sin cuenta, y nadie por el camino puede leer un clip. Se
  encuentran en tu red. Con «En todas partes», servidores del proyecto [iroh](https://www.iroh.computer) les ayudan
  cuando estás fuera; tampoco ven los clips.
- Las contraseñas, las claves y los archivos copiados se quedan donde están. Lo que eliminas se elimina en todas partes.

## Una app y un teclado para Android

<p align="center">
  <picture>
    <source media="(prefers-reduced-motion: reduce) and (prefers-color-scheme: dark)" srcset="../../docs/images/cards-dark-still.webp">
    <source media="(prefers-reduced-motion: reduce)" srcset="../../docs/images/cards-light-still.webp">
    <source media="(prefers-color-scheme: dark)" srcset="../../docs/images/cards-dark.webp">
    <img src="../../docs/images/cards-light.webp" width="410" alt="Los clips en el móvil, primero como tarjetas y luego como lista, con un clip en cada fila.">
  </picture>
  <picture>
    <source media="(prefers-reduced-motion: reduce) and (prefers-color-scheme: dark)" srcset="../../docs/images/swipe-dark-still.webp">
    <source media="(prefers-reduced-motion: reduce)" srcset="../../docs/images/swipe-light-still.webp">
    <source media="(prefers-color-scheme: dark)" srcset="../../docs/images/swipe-dark.webp">
    <img src="../../docs/images/swipe-light.webp" width="410" alt="Alguien escribe “Sounds great see you at eight” deslizando el dedo por las letras del teclado.">
  </picture>
</p>

<p align="center">
  <picture>
    <source media="(prefers-reduced-motion: reduce) and (prefers-color-scheme: dark)" srcset="../../docs/images/translate-dark-still.webp">
    <source media="(prefers-reduced-motion: reduce)" srcset="../../docs/images/translate-light-still.webp">
    <source media="(prefers-color-scheme: dark)" srcset="../../docs/images/translate-dark.webp">
    <img src="../../docs/images/translate-light.webp" width="410" alt="Alguien escribe “We are at the station” en inglés y el chat lo recibe en español.">
  </picture>
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="../../docs/images/looks-dark.webp">
    <img src="../../docs/images/looks-light.webp" width="410" alt="El teclado con cuatro aspectos, cada uno con otros colores.">
  </picture>
</p>

- **Tus clips de un vistazo,** como tarjetas o como lista. Guarda desde cualquier sitio con Compartir o seleccionando
  texto. Las capturas de pantalla se convierten solas en clips, si lo activas.
- **Un teclado con tus clips dentro.** Un toque pone un clip en cualquier app, y varios rellenan un formulario uno a
  uno. Lo que acabas de copiar espera encima de las teclas.
- **También escribe.** Desliza el dedo por las letras, deja que termine tus palabras o habla. Conoce seis idiomas, dos
  a la vez, y aprende las palabras que usas.
- **Traduce mientras escribes,** a 19 idiomas y sin internet.
- **Con el aspecto que quieras:** los colores de tu fondo de pantalla, un color, un degradado o una imagen tuya. Tú
  decides la altura, la fila de números y el sitio.
- **Los GIF y los stickers** vienen de [KLIPY](https://klipy.com), con una clave propia y gratuita.
- **Lo que escribes se queda en el móvil.** También hay un widget y un bloqueo con tu dedo o tu cara.
- Android solo muestra el portapapeles a la app que está delante y al teclado elegido. Por eso, las demás copias
  llegan cuando abres Copyard o su teclado.

## Encuentra un clip con solo describirlo

<p align="center">
  <picture>
    <source media="(prefers-reduced-motion: reduce) and (prefers-color-scheme: dark)" srcset="../../docs/images/ask-dark-still.webp">
    <source media="(prefers-reduced-motion: reduce)" srcset="../../docs/images/ask-light-still.webp">
    <source media="(prefers-color-scheme: dark)" srcset="../../docs/images/ask-dark.webp">
    <img src="../../docs/images/ask-light.webp" width="410" alt="“links from yesterday” (enlaces de ayer) deja dos enlaces en la lista, y “pictures from Chrome” (imágenes de Chrome), la única imagen de Chrome.">
  </picture>
  <picture>
    <source media="(prefers-reduced-motion: reduce) and (prefers-color-scheme: dark)" srcset="../../docs/images/meaning-dark-still.webp">
    <source media="(prefers-reduced-motion: reduce)" srcset="../../docs/images/meaning-light-still.webp">
    <source media="(prefers-color-scheme: dark)" srcset="../../docs/images/meaning-dark.webp">
    <img src="../../docs/images/meaning-light.webp" width="410" alt="Ningún clip contiene la palabra “vacation” (vacaciones), pero la búsqueda encuentra uno que dice “Holiday in Lisbon” (viaje a Lisboa).">
  </picture>
</p>

- **Di lo que recuerdas:** “links from yesterday” (enlaces de ayer), “screenshots from Chrome last week” (capturas de
  Chrome de la semana pasada), “code from 3 days ago” (código de hace 3 días). Copyard entiende inglés y turco, y la
  lista cambia mientras escribes.
- **Busca por el significado:** “vacation” (vacaciones) encuentra la nota sobre un viaje (“holiday”), y “car” (auto),
  una sobre un vehículo. Funciona sin conexión, con una lista de palabras que puedes descargar en la configuración
  (10 MB).
- **Busca en imágenes:** también se encuentra el texto que hay dentro de una imagen, en Windows y macOS.
- Los acentos, las mayúsculas y los errores al escribir no estorban.
- <kbd>Alt</kbd>+<kbd>Enter</kbd> muestra qué más copiaste en ese momento.
- `type:image in:work since:7d` lo dice con exactitud.

## Carpetas que aprenden, con IA en tu equipo

<p align="center">
  <picture>
    <source media="(prefers-reduced-motion: reduce) and (prefers-color-scheme: dark)" srcset="../../docs/images/folders-dark-still.webp">
    <source media="(prefers-reduced-motion: reduce)" srcset="../../docs/images/folders-light-still.webp">
    <source media="(prefers-color-scheme: dark)" srcset="../../docs/images/folders-dark.webp">
    <img src="../../docs/images/folders-light.webp" width="410" alt="Dos clips van a la carpeta Lisbon (Lisboa). El siguiente clip que encaja llega con la sugerencia de esta carpeta, y un clic la acepta.">
  </picture>
  <picture>
    <source media="(prefers-reduced-motion: reduce) and (prefers-color-scheme: dark)" srcset="../../docs/images/island-dark-still.webp">
    <source media="(prefers-reduced-motion: reduce)" srcset="../../docs/images/island-light-still.webp">
    <source media="(prefers-color-scheme: dark)" srcset="../../docs/images/island-dark.webp">
    <img src="../../docs/images/island-light.webp" width="410" alt="Después de copiar algo, un pequeño aviso en la parte de arriba de la pantalla ofrece la carpeta Lisbon (Lisboa), y un clic pone el clip ahí. Más tarde, el aviso muestra qué clip se pega después.">
  </picture>
</p>

- **Los grupos se forman solos.** Desde la primera copia, Copyard ve de qué trata un clip y muestra los grupos en el
  panel: código, prompts de IA, compras, dinero, viajes, recetas y más. Tú no haces nada. Un clip que no encaja bien en
  ninguno se queda donde está.
- **Aprende de ti.** Pon algunos clips en una carpeta y Copyard ofrecerá esa carpeta para el próximo que encaje: en la
  lista o en un pequeño aviso en la parte de arriba de la pantalla. Un clic la acepta.
- **Se queda contigo.** Todo esto se basa en las palabras de un clip, su app y su sitio web. No es un chatbot ni un gran
  modelo de lenguaje, y para esto nada sale de tu equipo.
- Las **reglas** ordenan sin preguntar: todo lo que viene de una app, de un sitio o que contiene cierta palabra.
- Las carpetas pueden contener carpetas. Puedes fijar los clips importantes y ponerles nombres y notas para tenerlos a
  mano, y deshacer lo que eliminaste, moviste o fijaste.

## Pega a tu manera

<p align="center">
  <picture>
    <source media="(prefers-reduced-motion: reduce) and (prefers-color-scheme: dark)" srcset="../../docs/images/form-dark-still.webp">
    <source media="(prefers-reduced-motion: reduce)" srcset="../../docs/images/form-light-still.webp">
    <source media="(prefers-color-scheme: dark)" srcset="../../docs/images/form-dark.webp">
    <img src="../../docs/images/form-light.webp" width="410" alt="Un clip con un nombre, una dirección de correo y un número de teléfono completa un formulario. Cada Ctrl+V pega la línea siguiente en el campo siguiente.">
  </picture>
  <picture>
    <source media="(prefers-reduced-motion: reduce) and (prefers-color-scheme: dark)" srcset="../../docs/images/stack-dark-still.webp">
    <source media="(prefers-reduced-motion: reduce)" srcset="../../docs/images/stack-light-still.webp">
    <source media="(prefers-color-scheme: dark)" srcset="../../docs/images/stack-dark.webp">
    <img src="../../docs/images/stack-light.webp" width="410" alt="Se copian tres líneas una tras otra. Después, Ctrl+V las pega en una nota en el mismo orden.">
  </picture>
</p>

- **Completa un formulario con una sola copia.** Presiona <kbd>Ctrl</kbd>+<kbd>Enter</kbd> sobre un clip con varias
  líneas o celdas, y cada <kbd>Ctrl</kbd>+<kbd>V</kbd> pega la siguiente.
- **Reúne primero, pega después.** Copia varias cosas sin ir y venir, y pégalas en el mismo orden.
- **Cámbialo al pegar:** sin formato, en mayúsculas, con las líneas ordenadas, como JSON ordenado, o un enlace sin sus
  códigos de rastreo.
- Arrastra clips a otras apps, o deja que Copyard los escriba donde no se permite pegar (Windows).

¿Lo prefieres más pequeño? Además del panel ancho hay un menú que se abre junto al puntero. Un número pega un clip, y
las carpetas se abren al lado. <kbd>Ctrl</kbd>+<kbd>B</kbd> cambia entre los dos.

<p align="center">
  <picture>
    <source media="(prefers-reduced-motion: reduce) and (prefers-color-scheme: dark)" srcset="../../docs/images/menu-dark-still.webp">
    <source media="(prefers-reduced-motion: reduce)" srcset="../../docs/images/menu-light-still.webp">
    <source media="(prefers-color-scheme: dark)" srcset="../../docs/images/menu-dark.webp">
    <img src="../../docs/images/menu-light.webp" width="640" alt="El menú pequeño de Copyard: nueve clips con números y, debajo, las carpetas. Una imagen copiada se muestra en grande; después, la carpeta Work (Trabajo) se abre junto al menú.">
  </picture>
</p>

## Capturas de pantalla, y las palabras que contienen

<p align="center">
  <picture>
    <source media="(prefers-reduced-motion: reduce) and (prefers-color-scheme: dark)" srcset="../../docs/images/screenshot-dark-still.webp">
    <source media="(prefers-reduced-motion: reduce)" srcset="../../docs/images/screenshot-light-still.webp">
    <source media="(prefers-color-scheme: dark)" srcset="../../docs/images/screenshot-dark.webp">
    <img src="../../docs/images/screenshot-light.webp" width="830" alt="Alguien elige una parte de la pantalla, desenfoca un número de tarjeta, dibuja una flecha hacia un código de reserva y escribe al lado “Needed at the gate” (hace falta en la puerta de embarque).">
  </picture>
</p>

- **Elige una ventana o una parte de la pantalla**, dibuja encima flechas, marcos, texto y números, y desenfoca lo que
  nadie debe ver. Después cópiala o guárdala. Funciona en Windows y en Linux con X11.
- **Copia palabras que no puedes seleccionar** (OCR): dibuja un marco alrededor de ellas, en un video, una foto o una
  página escaneada (Windows).
- **Tenlo a la vista:** una captura o un clip puede quedarse en la pantalla, encima de todas las ventanas, mientras
  trabajas con él.

<p align="center">
  <picture>
    <source media="(prefers-reduced-motion: reduce) and (prefers-color-scheme: dark)" srcset="../../docs/images/words-dark-still.webp">
    <source media="(prefers-reduced-motion: reduce)" srcset="../../docs/images/words-light-still.webp">
    <source media="(prefers-color-scheme: dark)" srcset="../../docs/images/words-dark.webp">
    <img src="../../docs/images/words-light.webp" width="410" alt="Alguien dibuja un marco alrededor del letrero de una calle en un video, y Copyard lee las palabras que tiene.">
  </picture>
  <picture>
    <source media="(prefers-reduced-motion: reduce) and (prefers-color-scheme: dark)" srcset="../../docs/images/keep-dark-still.webp">
    <source media="(prefers-reduced-motion: reduce)" srcset="../../docs/images/keep-light-still.webp">
    <source media="(prefers-color-scheme: dark)" srcset="../../docs/images/keep-dark.webp">
    <img src="../../docs/images/keep-light.webp" width="410" alt="Un código de reserva copiado se queda encima de las demás ventanas como una tarjeta pequeña mientras alguien lo escribe en un formulario.">
  </picture>
</p>

## Un servidor MCP para Claude, Codex y Cursor

<p align="center">
  <picture>
    <source media="(prefers-reduced-motion: reduce) and (prefers-color-scheme: dark)" srcset="../../docs/images/assistants-dark-still.webp">
    <source media="(prefers-reduced-motion: reduce)" srcset="../../docs/images/assistants-light-still.webp">
    <source media="(prefers-color-scheme: dark)" srcset="../../docs/images/assistants-dark.webp">
    <img src="../../docs/images/assistants-light.webp" width="410" alt="A un asistente le preguntan “When do we land, and where do I sit?” (¿Cuándo aterrizamos y dónde me siento?). Busca en la carpeta Lisbon (Lisboa), la única que puede leer, y responde.">
  </picture>
  <picture>
    <source media="(prefers-reduced-motion: reduce) and (prefers-color-scheme: dark)" srcset="../../docs/images/terminal-dark-still.webp">
    <source media="(prefers-reduced-motion: reduce)" srcset="../../docs/images/terminal-light-still.webp">
    <source media="(prefers-color-scheme: dark)" srcset="../../docs/images/terminal-dark.webp">
    <img src="../../docs/images/terminal-light.webp" width="410" alt="En una terminal, “copyard search lisbon” muestra tres clips, y “copyard copy 18” devuelve uno de ellos al portapapeles.">
  </picture>
</p>

Copyard habla el [Model Context Protocol](https://modelcontextprotocol.io), así que un asistente puede consultar algo
en tus clips o guardar uno nuevo. Pídele a Claude “la dirección que copié el lunes”.

- Está desactivado hasta que lo permitas, y tú eliges qué carpetas ven los asistentes.
- Nunca reciben contraseñas, claves ni clips de las apps que excluiste.
- La configuración muestra qué buscó y qué leyó cada asistente. Ten en cuenta que un asistente suele enviar lo que lee
  a la empresa que lo ofrece.

En la configuración están las líneas que conectan Claude Code, Claude Desktop, Codex y Cursor. En una terminal,
`copyard mcp --setup claude-code` las muestra.

## Un historial del portapapeles para la terminal

```sh
copyard search links from yesterday
copyard search in:work type:link --json
git diff | copyard add
copyard copy 42
```

Cada comando muestra texto sencillo para ti o JSON para un script. `copyard help` los explica todos, y `copyard guide`
muestra lo que puede hacer la app.

## Hecho para tu pantalla

<p align="center">
  <img src="../../docs/images/glass.webp" width="830" alt="El panel de Copyard sobre dos ventanas. En los bordes del cristal, el texto de detrás se curva y se invierte.">
</p>

- **En la muesca.** En un MacBook, al copiar algo sale de la muesca una pequeña señal: la app a la izquierda de la cámara
  y un bolsillo a la derecha. En las demás pantallas sale del borde superior.
- **Liquid Glass.** En macOS 26 y posteriores es el cristal del sistema. En Windows, Copyard curva la luz en los bordes
  del panel por su cuenta, si lo activas en la configuración.

## Privado desde el principio

<p align="center">
  <picture>
    <source media="(prefers-reduced-motion: reduce) and (prefers-color-scheme: dark)" srcset="../../docs/images/passwords-dark-still.webp">
    <source media="(prefers-reduced-motion: reduce)" srcset="../../docs/images/passwords-light-still.webp">
    <source media="(prefers-color-scheme: dark)" srcset="../../docs/images/passwords-dark.webp">
    <img src="../../docs/images/passwords-light.webp" width="410" alt="Una contraseña copiada se convierte en puntos en la lista. Un día después ya no está, y los demás clips siguen ahí.">
  </picture>
  <picture>
    <source media="(prefers-reduced-motion: reduce) and (prefers-color-scheme: dark)" srcset="../../docs/images/unseen-dark-still.webp">
    <source media="(prefers-reduced-motion: reduce)" srcset="../../docs/images/unseen-light-still.webp">
    <source media="(prefers-color-scheme: dark)" srcset="../../docs/images/unseen-dark.webp">
    <img src="../../docs/images/unseen-light.webp" width="410" alt="Dos pantallas durante una videollamada. El panel de Copyard se abre en la tuya, y los demás no lo ven.">
  </picture>
</p>

- Copyard no tiene cuentas ni telemetría. Se conecta a internet para buscar versiones nuevas, si quieres, para descargar
  listas de palabras e idiomas cuando se los pides, y para llegar a tus otros dispositivos cuando los has conectado.
- Lo que un gestor de contraseñas marca como privado no se guarda. El texto que parece una contraseña se oculta en la
  lista y, si lo activas, se borra un día después de que lo uses por última vez.
- Un interruptor oculta el panel a los demás cuando compartes tu pantalla (Windows).
- Puedes excluir apps y pausar el historial.

[Qué guarda Copyard, y dónde](../../docs/privacy.md)

## Descargas

| Sistema | Archivo | |
| --- | --- | --- |
| **Windows** 10 y 11 | [**Instalador (.exe)**](https://github.com/umutkocak/copyard/releases/latest/download/Copyard-windows-x64-setup.exe) | Para la mayoría de la gente. No necesita permisos de administrador. |
| | [Paquete (.msi)](https://github.com/umutkocak/copyard/releases/latest/download/Copyard-windows-x64.msi) | Para instalarlo para todos los usuarios de un equipo, o en muchos equipos. |
| | [Portátil (.zip)](https://github.com/umutkocak/copyard/releases/latest/download/Copyard-windows-x64-portable.zip) | Funciona desde cualquier carpeta y puede guardar ahí sus clips. |
| **macOS** 13 o posterior | [**Imagen de disco (.dmg)**](https://github.com/umutkocak/copyard/releases/latest/download/Copyard-macos-universal.dmg) | Para Apple silicon e Intel. |
| **Linux** (x86-64) | [**AppImage**](https://github.com/umutkocak/copyard/releases/latest/download/Copyard-linux-x64.AppImage) | Un solo archivo para la mayoría de las distribuciones. |
| | [.deb](https://github.com/umutkocak/copyard/releases/latest/download/Copyard-linux-x64.deb) | Debian, Ubuntu, Mint y otras. |
| | [.rpm](https://github.com/umutkocak/copyard/releases/latest/download/Copyard-linux-x64.rpm) | Fedora, openSUSE y otras. |
| | [.tar.gz](https://github.com/umutkocak/copyard/releases/latest/download/Copyard-linux-x64.tar.gz) | Solo los archivos. |
| **Android** 10 o posterior | [**Aplicación (.apk)**](https://github.com/umutkocak/copyard/releases/latest/download/Copyard-android-arm64.apk) | Para móviles y tabletas con procesador ARM de 64 bits, que son casi todos. |

Cada [versión](https://github.com/umutkocak/copyard/releases) detalla sus cambios e incluye las sumas de verificación
de sus archivos. En Windows, el instalador pregunta si Copyard puede mantenerse actualizado e iniciarse con Windows.
Las dos opciones también están en la configuración.

Copyard habla English, Deutsch, Español, Français, Português (Brasil), Türkçe y 简体中文, y empieza con el idioma de tu
sistema. [Otro idioma](../../CONTRIBUTING.md#translate-copyard) es un solo archivo.

<details>
<summary><b>Tu sistema te mostrará una advertencia. Aquí está el porqué y qué hacer.</b></summary>

<br>

Copyard todavía no está firmado, porque los certificados cuestan un dinero que un proyecto nuevo no tiene. Por eso los
sistemas dicen que no saben quién lo hizo.

- **Windows:** cuando aparezca “Windows protegió su PC”, elige **Más información** y luego **Ejecutar de todas formas**.
- **macOS:** abre Copyard una vez y haz clic en **Listo** (Done) en la advertencia. Después abre la configuración del
  sistema (**System Settings**), entra en **Privacidad y seguridad**, baja y elige abrirlo de todos modos (**Open
  Anyway**).
- **Linux:** marca la AppImage como ejecutable, en sus propiedades o con `chmod +x`.
- **Android:** permite que tu navegador o gestor de archivos instale apps cuando el móvil lo pregunte. Si Play Protect no conoce
  Copyard, elige **Instalar de todos modos**.

Para comprobar que un archivo viene de este repositorio y que nadie lo cambió por el camino, ejecuta
`gh attestation verify <file> --repo umutkocak/copyard` con la [CLI de GitHub](https://cli.github.com).

</details>

La primera vez que lo abres, Copyard pone en la lista unos cuantos clips que muestran cómo funciona todo. Si otra app ya
usa el atajo, Copyard te lo dice y toma uno parecido hasta que quede libre. No todo funciona en todos los sistemas:
[esta tabla](../../docs/architecture.md#what-differs-between-systems) muestra las diferencias.

## Comparación con otros gestores de portapapeles

| | Copyard 0.3 | [Ditto](https://github.com/sabrogden/Ditto) 3.25 | [CopyQ](https://github.com/hluk/CopyQ) 17.0 | [Maccy](https://github.com/p0deje/Maccy) 2.8 | [EcoPaste](https://github.com/ayangweb/EcoPaste) 2.4 | [KwikPaste](https://github.com/ManSanDADADA/KwikPaste) 2.1 |
| --- | --- | --- | --- | --- | --- | --- |
| Sistemas | Windows, macOS, Linux, Android | Windows | Windows, macOS, Linux | macOS | Windows, macOS, Linux | Windows, macOS |
| Aprende a qué carpeta pertenece un clip | **Sí** | No | No | No | No | No |
| Carpetas dentro de carpetas | **Sí** | **Sí** | **Sí** | No | No | No |
| Búsqueda por significado, sin conexión | **Sí**, opcional | No | No | No | No | No |
| La búsqueda perdona errores al escribir | **Sí** | No | No | **Sí**, opcional | No | No |
| La búsqueda encuentra las palabras en imágenes | Windows, macOS | No | No | **Sí** | No | Con una extensión |
| Reunir copias y pegarlas en orden | **Sí** | No | Con un script | No | No | No |
| Pegar una parte de un clip, como un número de teléfono | **Sí** | Copiar desde la vista previa | Copiar desde la vista previa | No | Copiar desde la vista previa | **Sí** |
| Cambiar el texto, por ejemplo a mayúsculas | **Sí** | **Sí** | Con un script | No | No | En parte |
| Oculta las contraseñas y claves que reconoce | **Sí** | Solo patrones propios | Con un script | Solo patrones propios | **Sí** | **Sí** |
| Omite lo que marcan los gestores de contraseñas | **Sí** | Solo la marca antigua | **Sí** | **Sí** | No | **Sí** |
| Capturas con flechas, texto y desenfoque | Windows, Linux (X11) | No | No | No | No | Con una extensión |
| Servidor MCP para asistentes de IA | **Sí** | No | No | No | No | No |
| Buscar y agregar clips en una terminal | **Sí** | Solo pegar uno | **Sí** | No | No | No |
| Scripts o plugins propios | No | **Sí** | **Sí** | Atajos de Apple | No | No |
| Sincronización entre equipos | **Sí**, directa | Red local | Carpeta compartida | No | No | **Sí** |
| Idiomas de la app | 7 | 29 | 35 | 33 | 2 | 2 |
| Instaladores firmados para el sistema | No | **Sí** | No | **Sí** | No | No |

Comprobado el 26 de diciembre de 2026 en el código fuente y los documentos de estas versiones. “No” significa que la
propia app no lo incluye. Si algo es incorrecto o está desactualizado,
[abre un issue](https://github.com/umutkocak/copyard/issues/new/choose), por favor.

Copyard es nuevo, mientras que mucha gente confía en Ditto, CopyQ y Maccy desde hace años. Si necesitas scripts propios, hoy una de las otras es la mejor opción.

## Si vienes de otra app

- **Ditto, CopyQ, Maccy, EcoPaste o KwikPaste:** tus clips antiguos pueden venir contigo. Abre **Importar y exportar** en
  la configuración, o ejecuta `copyard import ditto`.
- **El historial del portapapeles de Windows** (<kbd>Win</kbd>+<kbd>V</kbd>): la misma página importa lo que Windows
  todavía recuerda.
- **Flameshot, ShareX o Greenshot:** Copyard puede ocupar su lugar cuando marcas y compartes partes de la pantalla. No
  graba videos ni captura páginas enteras con desplazamiento.
- **ClipClip:** su historial está cifrado, así que solo pueden venir los clips que guardaste. Elige la carpeta que los
  contiene en **Importar y exportar**.

## Teclas

| Teclas | Qué hacen |
| --- | --- |
| <kbd>Enter</kbd> | Pegar |
| <kbd>Shift</kbd>+<kbd>Enter</kbd> | Pegar sin formato |
| <kbd>Ctrl</kbd>+<kbd>Enter</kbd> | Pegar sus líneas o celdas una por una |
| <kbd>1</kbd> a <kbd>9</kbd> | Pegar el clip con este número. En el panel ancho, con <kbd>Ctrl</kbd> |
| <kbd>Espacio</kbd> | Mostrar el clip completo |
| <kbd>Tab</kbd> | Convertir en filtro las palabras que escribiste, o pasar a la carpeta siguiente |
| <kbd>Alt</kbd>+<kbd>Enter</kbd> | Mostrar qué copiaste en ese momento |
| <kbd>Ctrl</kbd>+<kbd>P</kbd> | Fijar |
| <kbd>Ctrl</kbd>+<kbd>Shift</kbd>+<kbd>P</kbd> | Dejarlo en pantalla |
| <kbd>Ctrl</kbd>+<kbd>G</kbd> | Mover a una carpeta |
| <kbd>Ctrl</kbd>+<kbd>E</kbd> | Editar |
| <kbd>Ctrl</kbd>+<kbd>K</kbd> | Todo lo demás que puedes hacer con un clip |
| <kbd>Ctrl</kbd>+<kbd>B</kbd> | Cambiar entre el panel y el menú |

En Mac se usa <kbd>⌘</kbd> donde esta tabla dice <kbd>Ctrl</kbd>. En la configuración están todas las teclas.

## Velocidad

Medido el 26 de diciembre de 2026 con una compilación de lanzamiento en Windows 11, con un Ryzen 9 7900X3D, una Radeon RX
7800 XT y un monitor 4K. El tiempo va desde el momento en que Copyard recibe el atajo hasta que se muestra el panel con
todo su contenido.

| | Tiempo |
| --- | --- |
| El panel se abre | 12 ms (mediana de 19 aperturas) |
| El panel se abre con 100 000 clips | 11 a 14 ms (5 aperturas) |
| Lo mismo después de un descanso | 19 a 20 ms (2 aperturas) |
| Copyard se inicia | 0,2 s |

Unos segundos después de cerrar el panel, Copyard devuelve memoria, por eso la primera apertura después de un descanso
tarda un poco más. Mientras espera, ocupa unos 2 MB de RAM, tiene reservados unos 50 MB y usa como máximo 16 ms de tiempo de procesador cada
diez segundos, o unos 40 ms si está conectado con otros dispositivos. La configuración muestra los números de tu propio equipo en “Acerca de”.

## Preguntas

**¿Copyard es gratis?** Sí. No hay versión de pago, y el código está abierto bajo la Apache License 2.0.

**¿La IA envía mis clips a algún lugar?** No. Los grupos, las sugerencias de carpetas, la búsqueda por significado y la
lectura de imágenes ocurren en tu equipo y funcionan sin internet. Solo un asistente que conectes tú saca clips de
Copyard.

**¿Qué IA es?** Son tres cosas pequeñas. Una conoce palabras, sitios y apps que indican un tema, en siete idiomas, y forma
los grupos. Otra aprende de los clips que pones en carpetas, como un filtro de spam aprende de tu correo. La tercera es una
lista que sabe qué palabras están cerca unas de otras, en inglés y turco.

**¿Puede sincronizar mis clips entre ordenadores?** Sí, también con un teléfono Android. Conéctalos en los ajustes, en
«Dispositivos». Sin eso, no se envía nada a ninguna parte.

**¿El teclado envía lo que escribo?** No. Adivina, aprende y traduce en el móvil. Solo lo que buscas entre los GIF va a KLIPY,
y lo que dices, al reconocimiento de voz de tu móvil.

**¿Hay una app para el iPhone?** Todavía no.

**¿Funciona con Wayland?** En gran parte. Copyard muestra ahí su historial, pero Wayland no deja que las apps presionen
teclas por ti, así que pegas el clip elegido con <kbd>Ctrl</kbd>+<kbd>V</kbd>.

## Participa

Los errores, las ideas y los pull requests son bienvenidos. [CONTRIBUTING.md](../../CONTRIBUTING.md) explica cómo compilar
y probar Copyard, y [docs/architecture.md](../../docs/architecture.md), cómo funciona por dentro. Copyard se desarrolla en
Windows 11. Si usas Mac o Linux, un día con Copyard y un informe de lo que falla ayuda más que la mayoría del código.

Una estrella ayuda a otras personas a encontrar Copyard.

## Licencia

Copyard está hecho por [Umut Koçak](https://github.com/umutkocak) y todas las personas que
[participan](https://github.com/umutkocak/copyard/graphs/contributors). Es software libre bajo la
[Apache License 2.0](../../LICENSE).
