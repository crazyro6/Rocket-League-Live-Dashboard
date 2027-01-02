<div align="center">

<img src="../../public/logo.svg" width="96" height="96" alt="">

# RL Match Pulse

**Tu partida de Rocket League en la otra pantalla: el marcador, el rango de todos y tu MMR, en directo.**

<!-- languages -->
[English](../../README.md) · **Español** · [Português](README.pt-BR.md) · [Français](README.fr.md) · [Deutsch](README.de.md)

[![Última versión](https://img.shields.io/github/v/release/crazyro6/rl-match-pulse?label=versi%C3%B3n&color=2f80ed)](https://github.com/crazyro6/rl-match-pulse/releases/latest)
[![Descargas](https://img.shields.io/github/downloads/crazyro6/rl-match-pulse/total?label=descargas&color=2ea44f)](https://github.com/crazyro6/rl-match-pulse/releases)
[![Windows 10 | 11](https://img.shields.io/badge/Windows-10%20%7C%2011-0078D4)](#instalación)
[![Licencia MIT](https://img.shields.io/badge/licencia-MIT-lightgrey)](../../LICENSE)

[![Descargar para Windows](https://img.shields.io/badge/Descargar_para_Windows-2f80ed?style=for-the-badge)](https://github.com/crazyro6/rl-match-pulse/releases/latest/download/RL-Match-Pulse-setup.exe)

[Web y demo](https://roypara.com/pulse/) · [Novedades](https://github.com/crazyro6/rl-match-pulse/releases) · [Avisar de un fallo](https://github.com/crazyro6/rl-match-pulse/issues/new/choose)

</div>

App gratuita para Windows, en español e inglés.

![Una partida 2v2 en directo](../../.github/capturas/partida.png)

## Qué hace

**Partida**
- Marcador, reloj y eventos (goles, paradas, demoliciones…) según ocurren.
- Rango, división y MMR de cada jugador en 1v1, 2v2 y 3v3, con sus totales de carrera.
- El turbo de tu equipo. El del rival no se puede ver: el juego no lo envía mientras juegas.
- Panel de sesión: MMR ganado o perdido, victorias y derrotas, racha y medias.

**Perfil**
- Totales y medias de carrera; rango, MMR, partidas de la temporada y racha en cada modo; recompensas
  de temporada, tu MMR a lo largo del tiempo y tus últimas partidas.
- También el de cualquier otro jugador: búscalo por su nombre o pulsa **Perfil** en su tarjeta. A los
  que mires a menudo puedes añadirlos a favoritos.
- La app detecta quién eres a partir de tus partidas. Puedes poner otro en **Ajustes → Perfil**.

**Historial**
- Todas tus partidas, agrupadas en sesiones, con gráficas de MMR y tiempo jugado por periodo y modo.
- Una sesión termina tras 2 horas sin jugar (se puede cambiar) o al pulsar **Nueva**.
- **Ajustes → General** exporta e importa todo, incluidos favoritos, ajustes y overlays, para cambiar
  de PC.

**Overlay**
- Tus datos encima del juego: un overlay pequeño y otro completo, que salen en cada gol y se van al
  reanudarse el juego. Cada uno tiene su atajo (**Alt + P** y **Alt + O**, se pueden cambiar).
- Puedes dejarlos siempre a la vista. Al activarlo, la app te dice lo que cuesta y te pide confirmación.
- También funcionan en los menús del juego, con tu sesión y los jugadores de tu última partida. Se
  puede desactivar.
- En **Ajustes → Overlay** arrastras los elementos sobre una captura del juego y eliges qué enseña cada
  uno y de quién, su tamaño y la opacidad del fondo.
- Viene apagado. El juego tiene que estar en modo sin bordes.
- Mientras se ve algo encima, el juego va un poco menos fluido. Escondido, no.

**En segundo plano**
- Al cerrar la ventana, la app se queda junto al reloj y sigue grabando tus partidas. Para salir, clic
  derecho en su icono y **Salir**.
- Avisa cuando hay versión nueva. Si pulsas **Actualizar**, la descarga, la instala y se reabre sola.

| Perfil | Historial |
|---|---|
| ![Pestaña Perfil](../../.github/capturas/perfil.png) | ![Pestaña Historial](../../.github/capturas/historial.png) |

## Instalación

Necesitas Windows 10 u 11.

1. Descarga el instalador y ábrelo. No está firmado, así que Windows avisará: **Más información →
   Ejecutar de todas formas**.
2. Con Rocket League cerrado, edita `TAGame\Config\DefaultStatsAPI.ini` en la carpeta donde está
   instalado el juego y cambia `PacketSendRate=0` por `PacketSendRate=30`. Deja el resto como está.
3. Abre el juego y entra en una partida. La app se conecta sola.

La primera vez, la app te pregunta el idioma y te guía por estos pasos. Para verlos otra vez:
**Ajustes → Acerca de**. Para probarla sin el juego: **Ajustes → Acerca de → Modo demo**.

### Si algo no funciona

| Qué pasa | Qué hacer |
|---|---|
| No se conecta, o el panel va a tirones | El juego guarda su propia copia de los ajustes en `Documentos\My Games\Rocket League\TAGame\Config\TAStatsAPI.ini`. Con el juego cerrado, comprueba que ahí también ponga `PacketSendRate=30` y que `Port` sea el de **Ajustes → Conexión con el juego** (49123). |
| A un jugador le sale «Sin datos de rango» | Prime no lo encuentra. En Switch es normal. |
| La app cree que eres otro jugador | Pulsa **Soy yo** en tu tarjeta. Lo recuerda. |
| Tu MMR está en gris y pone «Pendiente» | Aún no cuenta tu última partida: el juego tarda alrededor de un minuto en actualizarlo. Las casuales no lo cambian. |
| El juego dice que hay un inicio de sesión duplicado | Has puesto un token de Prime de la cuenta con la que juegas. Usa el de una cuenta secundaria o quítalo. |

## Rangos y privacidad

La partida se lee de la **Stats API**, los datos que el propio juego ofrece en tu PC. No incluye
rangos: esos vienen de [Prime](https://prime.rocketplanet.gg).

```
App → roypara.com/api/rank → servidor propio → Prime
```

- No necesitas cuenta ni configurar nada.
- La app envía el nombre y el ID de los jugadores de la partida, incluido tú, y de quien busques. El
  servidor no guarda registro de a quién se consulta. Su código está en [`server/`](../../server/README.md).
- Si el servidor no responde, los rangos de la partida se piden a tracker.gg, que a menudo los bloquea.
- La app también pregunta a GitHub si hay versión nueva.
- Tu historial y tus favoritos se quedan en tu PC.

**Con tu propio token (opcional).** Si tienes acceso aprobado a
[Prime](https://prime.rocketplanet.gg/access), pega tu token en **Ajustes → Rangos**. Tiene que ser de
una **cuenta de Epic secundaria**: Prime entra al juego con ella, y con tu cuenta principal te echaría
de la partida.

## Rendimiento

En una partida 1v1 real de 7 minutos (i5-14600KF): ventana visible, 2,6 % de un núcleo y 90 MB; en la
bandeja, 0,1 % y 4-6 MB. El overlay puede costar algo de fluidez mientras se ve. Todas las medidas y
cómo se hicieron, en [Performance](../../README.md#performance) (en inglés).

## Desarrollo y contribuir

La app está hecha con [Tauri](https://tauri.app): Rust y React. Cómo compilarla y cómo está organizada,
en [Development](../../README.md#development) (en inglés). Para colaborar, mira
[CONTRIBUTING.md](../../CONTRIBUTING.md); puedes escribir en español.

## Apoya el proyecto

La app es gratuita. Si te gusta, puedes [invitarme a un café en Ko-fi](https://ko-fi.com/roypara).

## Licencia y aviso legal

El código es [MIT](../../LICENSE). La licencia no cubre los iconos de rango ni las imágenes del juego,
de Epic Games, ni el botón de Ko-fi.

App no oficial, sin relación con Psyonix ni Epic Games.

Portions of the materials used are trademarks and/or copyrighted works of Epic Games, Inc. All
rights reserved by Epic. This material is not official and is not endorsed by Epic.
