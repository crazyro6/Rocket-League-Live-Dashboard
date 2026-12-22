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
3. En la app, **Ajustes → Rangos**, pega el token y pulsa **Guardar y comprobar**. Te dice
   hasta cuándo vale y te avisa si es de la cuenta con la que juegas.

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
Al cerrarla se queda en la **bandeja del sistema** (junto al reloj) y sigue registrando
tus partidas. Clic en el icono para abrirla; clic derecho y **Salir** para cerrarla.

En **Ajustes** se configura todo: idioma, arranque con Windows, segundo plano, siempre
visible, qué se ve en el panel, frecuencia de actualización, token de Prime, cuándo
empieza una sesión nueva y el puerto de la Stats API.

---

## Desarrollo

Necesitas Node.js, Rust (rustup) y las *Build Tools* de Visual Studio con C++.

- `npm run dev` — abre la app con recarga en caliente (Vite + Tauri).
- `npm run app` — genera el instalador en
  `src-tauri/target/release/bundle/nsis/`.
- `npm test` — tests de los rangos de Prime y del filtrado de mensajes del juego.
- `npm run lint` — ESLint.

Para probar sin el juego: **Ajustes → Acerca de → Modo demo**, o cambia el puerto de la
Stats API en Ajustes para conectarte a un juego simulado.

El logo se genera con `python design/logo/build.py`; de `app-icon.svg` salen los iconos
con `npx tauri icon`. `icon.ico` y `tray.png` usan el dibujo `-small` en los tamaños pequeños.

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

## Rendimiento

La app corre a la vez que el juego, así que gasta lo mínimo. Medido con una partida
simulada de 60 mensajes por segundo, en ciclos reales de CPU (el contador normal de
Windows muestrea cada ~15 ms y con ráfagas tan cortas da cifras al azar):

| | 0.1 | 0.2 |
|---|---|---|
| Partida a la vista | 10,5 % de un núcleo | 1,8 % |
| Partida a la vista, modo Ahorro | no existía | 0,9 % |
| Partida con la app en la bandeja | no existía | 0,5 % |
| Memoria de vídeo | ~70 MB | 0 |
| Memoria privada | ~215 MB | ~125 MB |

De dónde sale, por si se toca algo de esto:

- **Nada de animaciones continuas.** Una sola obliga a redibujar a los hercios del monitor.
- **Los mensajes se agrupan en Rust** (`stats_connect`) y se mandan 10, 4 o 1 vez por
  segundo. El socket se lee siempre al momento para no hacer esperar al juego.
- **Se descarta antes de analizar** (`src/messages.js`): eventos que no se usan y estados
  que ya tienen otro más nuevo detrás.
- **Cada tarjeta se repinta solo si cambia algo suyo**, y nada si nadie mira la ventana.
- **Sin aceleración por GPU** (`additionalBrowserArgs`): con tan poco que pintar gasta la
  misma CPU, y deja la gráfica entera para el juego.
- **Prioridad por debajo de lo normal**: si falta CPU, espera la app.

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

La web de descarga está planificada en [docs/plan-pagina-web.md](docs/plan-pagina-web.md).
