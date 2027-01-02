<p align="center">
  <img src="assets/puwbar.png" width="96" alt="Icono de PuwBar">
</p>

<h1 align="center">PuwBar</h1>

<p align="center"><b>Una barra de tareas de cristal para Windows 11.</b></p>

<p align="center">
  Convierte la barra de tareas de Windows en cristal flotante, con Inicio, Configuración rápida y menús a juego.<br>
  Gratis y de código abierto. El instalador ocupa menos de 1 MB.
</p>

<p align="center"><a href="README.md">English</a> · <a href="README.vi.md">Tiếng Việt</a> · <a href="README.zh-CN.md">简体中文</a> · <a href="README.ko.md">한국어</a> · <a href="README.ja.md">日本語</a> · <a href="README.th.md">ไทย</a> · <b>Español</b> · <a href="README.pt.md">Português</a> · <a href="README.de.md">Deutsch</a> · <a href="README.ru.md">Русский</a> · <a href="README.fr.md">Français</a> · <a href="https://github.com/erikpuw/puwbar/releases/latest"><img src="https://img.shields.io/github/v/release/erikpuw/puwbar?label=%C3%9Altima%20versi%C3%B3n" alt="Última versión" valign="middle"></a></p>

<p align="center"><img src="assets/readme/tour.webp" width="100%" alt="Dos escritorios lado a lado, Liquid Glass a la izquierda y sin cristal a la derecha: una página se desplaza detrás de la barra de tareas y luego se abren Configuración rápida y el Calendario"></p>

<p align="center"><sub>La misma barra de tareas con dos estilos: <b>Liquid Glass</b> a la izquierda y sin cristal (estilo <b>Windows 11</b>) a la derecha. Cambia en <b>Configuración → Aspecto</b>.</sub></p>

> **Descárgalo solo desde la fuente del autor.** PuwBar se publica únicamente en [github.com/erikpuw/puwbar](https://github.com/erikpuw/puwbar). Las copias de otros sitios pueden estar modificadas.

[Instalar](#instalar) · [Cristal](#cristal) · [Siete estilos](#siete-estilos) · [Cristal a juego](#cristal-a-juego) · [Bandeja del sistema](#bandeja-del-sistema) · [Widgets](#widgets) · [Conviene saber](#conviene-saber) · [Compilar](#compilar)

## Instalar

1. Descarga `puwbar-setup-v*-x64.exe` en la [última versión](https://github.com/erikpuw/puwbar/releases/latest) y ejecútalo.
2. Haz clic en el icono de PuwBar en la bandeja del sistema para abrir **Configuración**.

Requiere Windows 11 (x64). Si usas un mod de Windhawk que cambia la barra de tareas, desactívalo primero para evitar conflictos.

## Cristal

El estilo predeterminado, **Esmerilado flotante**, desenfoca lo que hay detrás de la barra de tareas. **Liquid Glass** también curva el fondo en los bordes como una lente, ilumina el borde cerca del puntero y ondula al hacer clic. Las piezas más anchas parecen más gruesas y el brillo del borde cambia según el fondo y el movimiento. Si desactivas los efectos de transparencia en Windows, Liquid Glass pasa a un color sólido.

<p align="center"><img src="assets/readme/glass.webp" width="100%" alt="Primer plano de la barra: una banda verde oscuro se suaviza bajo el cristal esmerilado a la izquierda y se curva en el borde de Liquid Glass a la derecha"></p>

Puedes ajustar la oscuridad, el desenfoque y el tono (Sistema, Claro u Oscuro) por separado para la barra de tareas y los menús.

## Siete estilos

Elige uno en **Configuración → Aspecto**. Se aplica al instante.

<table>
<tr>
<td colspan="2" valign="top"><img src="assets/readme/style-liquid-glass.webp" width="100%" alt="Estilo Liquid Glass"><br><b>Liquid Glass</b><br>Los bordes curvan el fondo y recogen sus colores. Solo se muestra en el monitor principal y algunos grabadores de pantalla no pueden capturarlo.</td>
</tr>
<tr>
<td width="50%" valign="top"><img src="assets/readme/style-frosted.webp" alt="Estilo Esmerilado flotante"><br><b>Esmerilado flotante (predeterminado)</b><br>Desenfoque ligero con sombra suave y brillo sutil.</td>
<td width="50%" valign="top"><img src="assets/readme/style-clear.webp" alt="Estilo Cristal claro"><br><b>Cristal claro</b><br>El fondo se mantiene nítido bajo un borde de cristal.</td>
</tr>
<tr>
<td width="50%" valign="top"><img src="assets/readme/style-flat.webp" alt="Estilo Esmerilado plano"><br><b>Esmerilado plano</b><br>Desenfoque con borde fino y sombra ligera.</td>
<td width="50%" valign="top"><img src="assets/readme/style-reflection.webp" alt="Estilo Reflejo"><br><b>Reflejo</b><br>Sin fondo ni borde. Los iconos se reflejan debajo.</td>
</tr>
<tr>
<td width="50%" valign="top"><img src="assets/readme/style-transparent.webp" alt="Estilo Totalmente transparente"><br><b>Totalmente transparente</b><br>La barra de tareas nativa sin fondo ni línea divisoria.</td>
<td width="50%" valign="top"><img src="assets/readme/style-windows-11.webp" alt="Estilo Windows 11"><br><b>Windows 11</b><br>Sin cristal. El color de Windows con esquinas redondeadas.</td>
</tr>
</table>

## Cristal a juego

Los menús y paneles también pueden usar cristal esmerilado. Activa o desactiva cada uno en **Configuración → Superficies de cristal**.

<table>
<tr>
<td width="50%" valign="top"><img src="assets/readme/glass-start.webp" alt="Menú Inicio en cristal"><br><b>Menú Inicio</b> y Búsqueda</td>
<td width="50%" valign="top"><img src="assets/readme/glass-quick-settings.webp" alt="Configuración rápida en cristal"><br><b>Configuración rápida</b></td>
</tr>
<tr>
<td width="50%" valign="top"><img src="assets/readme/glass-calendar.webp" alt="Calendario en cristal"><br><b>Notificaciones</b> y <b>Calendario</b></td>
<td width="50%" valign="top"><img src="assets/readme/glass-jump-list.webp" alt="Jump List en cristal"><br><b>Jump Lists</b>, menús contextuales, información sobre herramientas y vistas previas</td>
</tr>
</table>

## Bandeja del sistema

Integra la bandeja en la barra de tareas, divídela en grupos o haz ambas cosas.

<p align="center"><img src="assets/readme/tray.webp" width="100%" alt="Arriba: aplicaciones y bandeja integradas en una sola barra. Abajo: la misma barra dividida en grupos"></p>

<p align="center"><sub>Arriba: integrada. Abajo: integrada y dividida en grupos.</sub></p>

## Widgets

Controla el uso de CPU, memoria, red, gráficos y espacio libre en disco junto a la barra de tareas. Haz clic en CPU, RAM, red o gráficos para ver qué los está usando; PuwBar libera esa memoria al cerrar el panel.

<p align="center"><img src="assets/readme/widgets.webp" width="100%" alt="Widgets de la barra de tareas con el panel de detalles de CPU en Liquid Glass abierto encima"></p>

<p align="center"><sub>Anillos circulares compactos con el panel de detalles de CPU en Liquid Glass abierto.</sub></p>

<p align="center"><img src="assets/readme/widgets-styles.webp" width="100%" alt="Cuatro estilos de widgets compactos apilados: anillo circular, anillo cuadrado, cuadrado minimalista y circular minimalista"></p>

<p align="center"><sub>De arriba abajo: anillo circular, anillo cuadrado, cuadrado minimalista y circular minimalista. Desactiva Estilo compacto en <b>Configuración → Widgets</b> para volver a la fila de texto clásica.</sub></p>

## Conviene saber

| | |
|---|---|
| **Ligero** | Usa muy poca memoria y casi nada de CPU en reposo. |
| **Funciones de Windows** | Los iconos de la bandeja, iconos ocultos, menús contextuales, Inicio y vistas previas funcionan como siempre. |
| **Posición** | Sigue los ajustes de Windows, en cualquier borde de la pantalla, alineada a la izquierda o al centro. |
| **Widgets** | Muestra el uso del procesador, memoria, red y gráficos, además del espacio libre en cada unidad, en cápsulas de cristal junto a la barra de tareas. Cada uno tiene su propia cápsula. Haz clic en CPU, RAM, red o gráficos para ver las apps principales o la velocidad en vivo; PuwBar libera esa memoria al cerrar el panel. Desactivados por defecto. Activa cada uno en **Configuración → Widgets**. Las cápsulas se ocultan una por una si falta espacio. También se ocultan cuando la barra está en el borde izquierdo o derecho. |
| **Idiomas** | Vietnamita, inglés, chino simplificado, japonés, coreano, tailandés, español, portugués, alemán, ruso y francés. Al instalarlo usa el idioma de Windows. Cambia en **Configuración → Sistema**. |
| **Iniciar con Windows** | Pide permiso de administrador una vez para arrancar al iniciar sesión. Si lo rechazas, igualmente inicia, solo un poco más tarde. |
| **Salir** | Haz clic derecho en el icono de la bandeja y elige **Salir de PuwBar** para volver a la barra predeterminada. Si no puedes pulsar el icono, pulsa `Ctrl+Alt+Shift+X`. |
| **Recuperación** | Si PuwBar se cierra inesperadamente, vuelve la barra predeterminada y PuwBar se reinicia solo. Si falla durante el primer minuto, permanece cerrado. |
| **Desinstalar** | Abre **Aplicaciones instaladas** en la configuración de Windows y quita PuwBar. |

PuwBar funciona dentro del Explorador de Windows mientras se ejecuta. No reemplaza ningún archivo de Windows.

## Compilar

Requiere Windows 11 (x64), Rust stable, MSVC Build Tools y Windows SDK `10.0.26100.0` o posterior.

```powershell
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
powershell -ExecutionPolicy Bypass -File .\scripts\build-dist.ps1
```

El instalador se genera en `dist\puwbar-setup-v<version>-x64.exe`.

## Colaboradores

Gracias a todas las personas que han ayudado a mejorar PuwBar.

<a href="https://github.com/erikpuw/puwbar/graphs/contributors">
  <img src="https://contrib.rocks/image?repo=erikpuw/puwbar" alt="Colaboradores" />
</a>

## Apoyo

Si te gusta PuwBar, puedes invitarme a un café: [paypal.me/erikpuw](https://paypal.me/erikpuw).

## Licencia

[MIT](LICENSE)

<sub>Las imágenes son ilustraciones con iconos de ejemplo. Tus aplicaciones conservan sus propios iconos.</sub>
