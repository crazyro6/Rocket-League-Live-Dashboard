# RL Match Pulse

Tu partida de Rocket League en la otra pantalla: marcador, rango de todos los jugadores y tu
MMR, en directo. App gratis para Windows, en español e inglés.

**[Descargar](https://github.com/crazyro6/Rocket-League-Live-Dashboard/releases/latest/download/RL-Match-Pulse-setup.exe)** ·
[Web y demo](https://roypara.com/pulse/) · [English](https://roypara.com/en/pulse/) ·
[Novedades](https://github.com/crazyro6/Rocket-League-Live-Dashboard/releases)

![Una partida 2v2 en directo](.github/capturas/partida.png)

## Qué hace

**Partida**
- Marcador, tiempo y eventos (goles, paradas, demoliciones…) según pasan.
- Rango, división y MMR de cada jugador en 1v1, 2v2 y 3v3, con sus totales de carrera.
- Turbo de tu equipo. El del rival no se ve: el juego no lo envía mientras juegas.
- Panel de la sesión: MMR ganado o perdido, balance, racha y medias.

**Perfil**
- Totales de carrera y medias; rango, MMR, partidas de la temporada y racha en todos los modos;
  recompensas de temporada, evolución de tu MMR y últimas partidas.
- También el de cualquier otro jugador: búscalo por su nombre o pulsa **Perfil** en su tarjeta.
  Guarda en favoritos a los que mires a menudo.
- Tu jugador se detecta en las partidas. Se puede fijar otro en **Ajustes → Perfil**.

**Historial**
- Todas tus partidas, agrupadas en sesiones, con gráficas de MMR y tiempo jugado por periodo y modo.
- Una sesión termina tras 2 horas sin jugar (se puede cambiar) o al pulsar **Nueva**.
- En **Ajustes → General** se exporta e importa todo, con favoritos, ajustes y overlays, para cambiar de PC.

**Overlay**
- Tus datos por encima del juego: uno pequeño y uno completo, que salen con cada gol y se van al
  reanudarse. Cada uno tiene su atajo (**Alt + P** y **Alt + O**, se pueden cambiar).
- Se pueden dejar siempre a la vista. Al activarlo, la app avisa de lo que cuesta y pide confirmarlo.
- En los menús del juego también: tu sesión y los jugadores de la última partida. Se puede quitar.
- En **Ajustes → Overlay** se colocan los elementos arrastrándolos sobre una captura del juego, y se
  elige de cada uno qué enseña y de quién, su tamaño y la opacidad del fondo.
- Viene apagado. El juego tiene que estar en modo sin bordes.
- Mientras se ve algo encima, el juego pierde algo de fluidez (cifras más abajo). Escondido, no.

**En segundo plano**
- Al cerrar la ventana sigue junto al reloj, apuntando tus partidas. Clic derecho en su icono y
  **Salir** para cerrarla del todo.
- Avisa cuando hay una versión nueva. Si pulsas **Actualizar**, la descarga, la instala y se vuelve a
  abrir sola.

| Perfil | Historial |
|---|---|
| ![Pestaña Perfil](.github/capturas/perfil.png) | ![Pestaña Historial](.github/capturas/historial.png) |

## Instalar

Necesita Windows 10 u 11.

1. Descarga el instalador y ábrelo. No está firmado, así que Windows avisará: **Más información →
   Ejecutar de todas formas**.
2. Con Rocket League cerrado, edita `TAGame\Config\DefaultStatsAPI.ini` en la carpeta donde está
   instalado el juego y cambia `PacketSendRate=0` por `PacketSendRate=30`. Lo demás déjalo como está.

3. Abre el juego y entra en una partida. La app se conecta sola.

La primera vez, la app pregunta el idioma y guía por estos pasos. Para volver a verlos:
**Ajustes → Acerca de → Guía de inicio**.

Para verla sin el juego: **Ajustes → Acerca de → Modo demo**.

### Si algo no va

| Qué pasa | Qué hacer |
|---|---|
| No se conecta, o el panel va a saltos | El juego guarda su propia copia de la configuración en `Documentos\My Games\Rocket League\TAGame\Config\TAStatsAPI.ini`. Con el juego cerrado, comprueba que ahí también ponga `PacketSendRate=30`, y que `Port` sea el mismo que en **Ajustes → Conexión con el juego** (49123). |
| Un jugador sale «Sin datos de rango» | Prime no lo encuentra. En Switch es lo normal. |
| La app cree que eres otro jugador | Pulsa **Soy yo** en tu tarjeta. Se queda guardado. |
| Tu MMR sale en gris y con «Pendiente» | Aún no cuenta tu última partida: el juego tarda alrededor de un minuto en actualizarlo. Las casuales no lo cambian, y el aviso se quita solo a los 10 minutos. |
| «Se detectó un ingreso duplicado» en el juego | Has puesto un token de Prime de la cuenta con la que juegas. Usa el de una secundaria, o quítalo. |

## Rangos y privacidad

La partida se lee de la **Stats API**, los datos que el propio juego ofrece en tu PC. No trae
rangos: esos salen de [Prime](https://prime.rocketplanet.gg).

```
App → roypara.com/api/rank → servidor propio → Prime
```

- No hace falta cuenta ni configurar nada.
- Se envían el nombre y el identificador de los jugadores de la partida, tú incluido, y los que
  busques. El servidor no deja registro de a quién se busca. El código está en [`server/`](server/README.md).
- Si el servidor no responde, los rangos de la partida se piden a tracker.gg, que bloquea a menudo.
- La app también pregunta a GitHub si hay una versión nueva.
- El historial y los favoritos se quedan en tu PC.

**Con tu propio token (opcional).** Quien tenga acceso aprobado en
[Prime](https://prime.rocketplanet.gg/access) puede pegar su token en **Ajustes → Rangos**, y la
app le preguntará directamente. Tiene que ser de una **cuenta secundaria de Epic**: Prime entra en
el juego con ella, y con la tuya te echaría de la partida.

## Rendimiento

Medido en una partida 1v1 real de 7 minutos con la versión 0.4.2 a la vista y la 0.4.0 en la
bandeja, en un PC con un i5-14600KF. Rocket League gastaba a la vez 1,8 núcleos y 6,5 GB.

| | CPU media | Máximo | Memoria |
|---|---|---|---|
| Ventana a la vista | 2,6 % de un núcleo | 6,2 % | 90 MB |
| En la bandeja | 0,1 % de un núcleo | 1,3 % | 4-6 MB |

Con el overlay encendido y la ventana cerrada, durante la partida: unos 10 MB y 0,5 % de un núcleo,
medido con un 2v2 simulado en un Windows de GitHub Actions, con el turbo a la vista.

Lo que nota el juego, medido con PresentMon en un 2v2 con bots (1440p, 165 Hz, Radeon RX 9060 XT):

| Overlay | FPS | Del fotograma a la pantalla |
|---|---|---|
| Escondido | 232 | 1,4 ms |
| A la vista | 219 | 8,5 ms |

Es el peor caso, no siempre pasa: con una ventana encima, Windows a veces compone la imagen en vez de
pasarla directa al monitor. Lo decide él, y cambia de una vez que abres el juego a otra con el mismo
overlay. No lo evita usar otro tipo de ventana (en capas, DirectComposition, opaca) ni añadir una
transparente a pantalla completa: en 8 aperturas costó 19 de 32 veces sin ella y 15 de 32 con ella.
Lo único seguro es esconderlo mientras se juega, y por eso de serie solo sale con los goles.

Se mide en ciclos de CPU, sumando los procesos de WebView2. El contador normal de Windows da
cifras al azar con ráfagas tan cortas.

Para que siga así:
- En la bandeja no hay ventana: se destruye entera, y Rust sigue contando y guardando. Al arrancar con
  Windows ni se crea: los ajustes que hacen falta están en `prefs.json`.
- Nada de animaciones continuas: obligan a redibujar a los hercios del monitor.
- Los mensajes del juego se leen al momento, pero se pasan a la ventana agrupados (10, 4 o 1 vez
  por segundo, según **Ajustes → Rendimiento**).
- El overlay son ventanas nativas con una imagen fija, que solo se cambia cuando cambia un dato.
- Sin GPU y con prioridad por debajo de lo normal: lo primero es el juego.

## Desarrollo

Hecha con [Tauri](https://tauri.app): Rust y React. Necesitas Node.js 24, Rust y las *Build Tools*
de Visual Studio con C++.

| Comando | |
|---|---|
| `npm install` | Dependencias |
| `npm run dev` | Abre la app con recarga en caliente |
| `npm test` y `npm run lint` | Tests de JavaScript y ESLint |
| `cargo test --lib` (en `src-tauri/`) | Tests de Rust de la app; en `core/`, `prime/` y `server/`, los suyos con `cargo test` |
| `npm run app` | Instalador, en `src-tauri/target/release/bundle/nsis/` |

Para probar una compilación sin chocar con la app instalada, dale otra identidad:
`npx tauri build --no-bundle --config '{"identifier":"com.rlmatchpulse.test"}'`

### Cómo está organizado

- **`core/`**: la partida (quién eres, el modo, quién gana), la sesión, el MMR, el historial con su
  copia de seguridad, a quién pedirle los rangos y cuándo, qué enseña el overlay y dónde va cada cosa,
  y el modo demo. En Rust, sin pantalla, red ni reloj propios: la app lo usa tal cual y la demo de la
  web, compilado a WebAssembly.
- **`src-tauri/src/`**, lo que un navegador no puede hacer:
  - `live.rs` se conecta al juego y se lo pasa a `core/`, haya ventana o no. Lo guarda en disco y,
    si hay ventana, le manda lo que ha cambiado.
  - `overlay.rs`: las ventanas del overlay encima del juego y sus atajos. Las pinta `draw.rs`, con
    Direct2D.
  - `ranks.rs` decide a quién preguntar los rangos: Prime, el servidor o tracker.gg.
  - `lib.rs`: ventana, bandeja, archivos y actualizaciones.
- **`src/`**, lo que se ve:
  - `live.js` recibe lo que cambia en la partida, la sesión y el historial, y pide lo que haga falta.
  - `welcome.js`: cuándo sale la guía de la primera vez y por qué paso va.
  - `ranks.js` guarda tu token de Prime y quién eres; los rangos se los pide a Rust.
  - `overlayModel.js`: lo que se puede elegir del overlay. El editor de los ajustes enseña lo que
    pinta Rust, así que se ve igual que en el juego.
  - `backup.js`: qué ajustes van en la copia de seguridad, y ponerlos al importarla.
  - `profile.js` y `updates.js`: la pestaña Perfil y las versiones nuevas (las instala `update_install`, en `lib.rs`).
- **`prime/`**: hablar con Prime, en Rust. Lo usan la app y el servidor.
- **`server/`**: el servidor de rangos, también en Rust.
- **`design/logo/`**: el logo y `build.py`, que lo genera (`cd design/logo && python build.py`).

Los datos están en `%APPDATA%\com.rlmatchpulse.desktop`: el historial en `sessions.json`, la
sesión en curso y quién eres en `session.json`, y en `prefs.json` una copia de los ajustes que usa
Rust, para arrancar sin ventana.

### Decisiones que no se ven en el código

- **Quién eres.** El juego no lo dice: se deduce de a quién sigue la cámara. **Soy yo** manda siempre.
- **Quién gana.** El marcador final; si un equipo entero se va, el que queda. Si después cambia el
  MMR, decide el MMR.
- **El modo** se sabe por el máximo de jugadores que ha habido: 2, 4 o 6.
- **Un cambio de MMR de más de 50** no es de una partida: se ajusta la cuenta sin apuntárselo a ninguna.

### Publicar una versión

1. Cambia la versión en `package.json`, `src-tauri/Cargo.toml` y `src-tauri/tauri.conf.json`.
2. Con el cambio en `main`, crea la etiqueta con las novedades como mensaje y súbela:
   `git tag -a vX.Y.Z -F novedades.md && git push origin vX.Y.Z`. GitHub compila el instalador, lo
   prueba y publica la release, con el archivo llamado exactamente `RL-Match-Pulse-setup.exe`: la
   web y el aviso de la app enlazan a ese nombre. Para verla antes en borrador, sin etiqueta:
   **Actions → Instalador → Run workflow**.

   La release lleva también `latest.json`, de donde se actualiza la app. Va firmada con el secreto
   `TAURI_SIGNING_PRIVATE_KEY`, que es la pareja de `pubkey` en `tauri.conf.json`. **Si esa clave se
   pierde, las apps instaladas ya no aceptan más actualizaciones** y hay que reinstalar a mano.
3. Recompila la [web de descarga](https://github.com/crazyro6/rl-pulse-landing-page), que lee la
   versión al compilarse.

La primera versión, una web local con Node, está en el historial, en el commit
[`f7c6749`](https://github.com/crazyro6/Rocket-League-Live-Dashboard/tree/f7c674964c6ad2619b260286af34e793e2df0112).

## Apoyar el proyecto

La app es gratis. Si te gusta, puedes [invitarme a un café en Ko-fi](https://ko-fi.com/roypara).

## Licencia

El código es [MIT](LICENSE): puedes usarlo, cambiarlo y compartirlo si mantienes el aviso de copyright.

No entran en la licencia, porque son de otros: los iconos de rango (`public/ranks/`) y las imágenes del
juego (`public/hud.webp` y las capturas), de Epic Games; y el botón de Ko-fi (`public/kofi.png`).

## Aviso legal

App no oficial, sin relación con Psyonix ni Epic Games.

Portions of the materials used are trademarks and/or copyrighted works of Epic Games, Inc. All
rights reserved by Epic. This material is not official and is not endorsed by Epic.
