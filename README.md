# Rocket League — Panel en vivo

App de escritorio para Windows, en tiempo real, para Rocket League. Lee la **Stats
API** que el juego expone en tu PC (`127.0.0.1:49123`) y muestra la partida en vivo:
marcador, jugadores, rangos/MMR, historial de la sesión, evolución de MMR y un feed de
eventos.

Está hecha con **Tauri**: un instalador de unos 4 MB que usa el WebView2 de Windows.
No hace falta Node ni ningún servidor para usarla.

---

## Funcionalidades

- **Marcador en vivo** desde la Stats API local: cada jugador con su nombre,
  plataforma, stats (score, goles, asistencias, saves, tiros, toques, demos) y barra
  de boost.
  - El boost del **equipo rival no se muestra** mientras juegas: la API solo envía
    ese dato de tu propio equipo (campo *spectator*), así que se oculta en vez de
    mostrar un "0" falso.
- **Panel de rango/MMR por jugador** de toda la partida, con datos de Prime (o de
  tracker.gg sin token): tier, división, MMR y victorias/goles/% de tiros. Un único **toggle global 1v1 / 2v2 / 3v3** cambia
  el modo mostrado para todos a la vez.
- **Detección fiable de victorias/derrotas**:
  - El ganador se decide por el **marcador final** (en RL no hay empates), salvo que
    el equipo rival entero abandone: entonces gana el que queda. En clasificatorias,
    el cambio de MMR tiene la última palabra (si sube, fue victoria).
  - "Tú" se identifica por **votación de cámara** (el objetivo de la cámara durante
    la sesión casi siempre eres tú), con **override manual**: haz clic en tu tarjeta
    para marcarte con el badge **YOU** (se guarda y persiste).
  - Las salidas/forfeits (partida destruida antes de `MatchEnded`) se cuentan también.
- **Historial de sesión** con W/L, racha actual (`🔥`/`🧊`) y marcador.
- **Seguimiento de MMR de la sesión**: MMR inicial → actual, delta total y el
  **delta por partida** junto a cada resultado. El MMR tarda ~1 min en actualizarse
  tras la partida, así que se hace *polling* y se reacciona cuando cambia de verdad.
- **Gráfica de MMR de la sesión** (sparkline) con mín/máx.
- **Stats acumuladas de la sesión**: win rate, goles/asistencias/saves (totales y por
  partida), % de tiro, demos, **MVPs** (el de mayor score del equipo ganador) y mejor
  racha.
- **Feed de eventos en vivo**: goles (con asistencia y velocidad), saves, epic saves,
  demoliciones, playmaker, MVP… resaltando los tuyos.
- **Sesión persistente**: el historial y el MMR sobreviven a recargas. Se reinicia
  solo tras ~6 h de inactividad (sesión nueva) o con el botón **"New session"**.

---

## Requisitos

- Windows 10/11 (WebView2 viene de serie).
- **Stats API de Rocket League** activada en `127.0.0.1:49123`.
- Sin token de Prime: `curl` en el PATH (viene de serie en Windows 10/11), para
  consultar tracker.gg sorteando su protección anti-bots.

---

## Rangos con Prime (opcional)

tracker.gg bloquea a menudo las consultas. Con una cuenta aprobada en
[Prime](https://prime.rocketplanet.gg/access) los rangos salen de ahí:

1. **Usa una cuenta secundaria de Epic** con Rocket League (es gratis). Prime entra
   en el juego con la cuenta del token: con tu cuenta principal te echaría de la
   partida ("se detectó un ingreso duplicado").
2. En la página de tu cuenta de Prime pulsa **Copy token**.
3. En la app, pulsa **Ajustes**, pega el token y **Guardar**.

El token se guarda solo en este PC. El acceso caduca (normalmente al mes); cuando
pase, el panel muestra un aviso. Sin token, se usa tracker.gg.

---

## Activar la Stats API en Rocket League

1. Antes de abrir el juego, edita:
   `\<Carpeta de instalación>\TAGame\Config\DefaultStatsAPI.ini`
2. Pon estos valores:
   - `PacketSendRate` = cualquier valor `> 0` (por ejemplo `60`; máximo `120`)
   - `Port` = `49123`
3. Guarda y abre Rocket League. Entra a una partida (o entrenamiento libre).

> Cualquier cambio en el `.ini` requiere reiniciar el juego.

---

## Uso diario

Instala `RL Match Pulse_<versión>_x64-setup.exe` y abre la app desde el menú Inicio.
Se conecta sola en cuanto entras a una partida y reconecta si cierras el juego.
En **Ajustes** puedes marcar *Abrir al iniciar Windows*: se abrirá minimizada al
iniciar sesión.

---

## Desarrollo

Necesitas Node.js, Rust (rustup) y las *Build Tools* de Visual Studio con C++.

- `npm run dev` — abre la app con recarga en caliente (Vite + Tauri).
- `npm run app` — genera el instalador en
  `src-tauri/target/release/bundle/nsis/`.
- `npm test` — tests de `src/prime.js`.
- `npm run lint` — ESLint.

Para probar sin el juego, `RL_STATS_ADDR=127.0.0.1:<puerto>` hace que la app se
conecte a otra dirección (por ejemplo, un juego simulado).

---

## Cómo funciona

- **Rust** (`src-tauri/src/lib.rs`) hace lo que el navegador no puede:
  - `stats_connect` abre la conexión TCP con la Stats API y manda cada trozo al front
    por un canal; `src/statsStream.js` lo convierte en un `ReadableStream`.
  - `tracker_fetch` lanza el `curl` del sistema contra la API de tracker.gg (solo esa
    URL), para esquivar el filtrado por *fingerprint* TLS.
- **React** (`src/`) hace el resto: parsea los mensajes del juego (`UpdateState`,
  `GoalScored`, `StatfeedEvent`, `MatchEnded`, `MatchDestroyed`…) y pide los rangos
  con `src/ranks.js`: a Prime (`src/prime.js`, con el HTTP de Tauri) si hay token, o
  a tracker.gg con caché y esperas para no provocar su bloqueo.

---

## Solución de problemas

- **Página en blanco / sin datos del juego**: revisa que la Stats API esté activada
  (`DefaultStatsAPI.ini`) y que estés dentro de una partida.
- **"Se detectó un ingreso duplicado" en el juego**: el token de Prime es de tu
  cuenta principal. Usa uno de una cuenta secundaria (ver *Rangos con Prime*).
- **Un jugador sale como "No tracker data"**: tracker.gg no lo tiene indexado todavía
  o falló la consulta; suele resolverse al reintentar (la app reintenta hasta 3 veces).
- **El badge YOU está en el jugador equivocado**: haz clic en tu tarjeta para fijarte
  manualmente (se guarda).
- **El delta de MMR de la última partida tarda**: es normal, el MMR del juego se
  actualiza ~1 min después; aparece como `…` hasta entonces.

---

## Notas de Git

Se recomienda excluir (ya está en `.gitignore`): `node_modules/`, `dist/`, `*.zip`,
`vite.log`, `src-tauri/target/`.
