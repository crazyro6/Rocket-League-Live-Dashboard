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
  tracker.gg si no responden): tier, división, MMR y victorias/goles/% de tiros. Un único **toggle global 1v1 / 2v2 / 3v3** cambia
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
- **Perfil**: totales de carrera, todos los modos con rango, MMR, partidas de la temporada y
  racha, recompensas, medias, evolución de tu MMR y últimas partidas. También de cualquier otro
  jugador, con el buscador o desde su tarjeta. Si la app aún no sabe quién eres, te lo pregunta
  una vez; se cambia en **Ajustes → Perfil**.
- **Historial de sesiones**: cada sesión se guarda sola con su inicio, su fin y sus
  partidas. Gráficas de MMR partida a partida, MMR ganado o perdido por sesión y tiempo
  jugado, con filtros por periodo y modo, y comparación con el periodo anterior.
- **Una sesión** empieza con la primera partida y termina tras 2 h sin jugar (se cambia
  en Ajustes) o con el botón **Nueva**.
- **Aviso de versión nueva**, con enlace para descargarla. No instala nada sola. También se
  puede buscar en **Ajustes → Acerca de**.
- **Copia de seguridad**: en **Ajustes → Sesión** se exporta todo el historial a un archivo y
  se importa en otro PC. Importar solo añade lo que falte. Actualizar la app no lo borra.

---

## Requisitos

- Windows 10/11 (WebView2 viene de serie).
- **Stats API de Rocket League** activada en `127.0.0.1:49123`.
- `curl` en el PATH (viene de serie en Windows 10/11), para leer tu MMR con la ventana
  cerrada y para tracker.gg.

---

## De dónde salen los rangos

De [Prime](https://prime.rocketplanet.gg), a través de un servidor propio
(`roypara.com/api/rank`, código en [`server/`](server/README.md)): no hace falta cuenta ni
configurar nada. Le llegan el ID y el nombre de los jugadores de tu partida, y nada más. Si no
responde, la app prueba con tracker.gg, que bloquea a menudo.

### Con tu propio token (opcional)

Con una cuenta aprobada en [Prime](https://prime.rocketplanet.gg/access), la app le pregunta
directamente:

1. **Usa una cuenta secundaria de Epic** con Rocket League (es gratis). Prime entra
   en el juego con la cuenta del token: con tu cuenta principal te echaría de la
   partida ("se detectó un ingreso duplicado").
2. En la página de tu cuenta de Prime pulsa **Copy token**.
3. En la app, **Ajustes → Rangos**, pega el token y pulsa **Guardar y comprobar**. Te dice
   hasta cuándo vale y te avisa si es de la cuenta con la que juegas.

El token se guarda solo en este PC. El acceso caduca (normalmente al mes); cuando
pase, el panel muestra un aviso. Al quitarlo, se vuelve al servidor.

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
- `npm test` — tests de rangos, servidor, sesión e historial. Los de la grabación:
  `cargo test --lib` dentro de `src-tauri/`.
- `npm run lint` — ESLint.

Para probar sin el juego: **Ajustes → Acerca de → Modo demo**, o cambia el puerto de la
Stats API en Ajustes para conectarte a un juego simulado.

El logo se genera con `python design/logo/build.py`; de `app-icon.svg` salen los iconos
con `npx tauri icon`. `icon.ico` y `tray.png` usan el dibujo `-small` en los tamaños pequeños.

---

## Cómo funciona

- **Rust** (`src-tauri/src/`) hace lo que el navegador no puede:
  - `recorder.rs` se conecta a la Stats API y graba **siempre**, haya ventana o no. Con
    ventana le manda lo nuevo cada poco. Sin ella guarda un resumen (eventos, estado
    final, cambios de jugadores y una muestra por minuto) con la hora de cada cosa.
  - Al cerrar a la bandeja **la ventana se destruye** y se vuelve a crear al abrirla.
    Entonces `attach` le entrega lo grabado: lo que ya se contó va marcado `old`.
  - `watch_mmr` mira tu MMR tras cada partida cuando no hay ventana.
  - `tracker_fetch` lanza el `curl` del sistema contra la API de tracker.gg (solo esa
    URL), para esquivar el filtrado por *fingerprint* TLS.
  - Las sesiones se guardan en `%APPDATA%\com.rlmatchpulse.desktop\sessions.json`. Lo grabado
    en la bandeja espera en `pending.json` hasta que se abre la ventana y lo pasa al historial.
- **React** (`src/`) hace el resto: `App.jsx` interpreta los mensajes del juego,
  `session.js` lleva la sesión en curso, `sessions.js` el historial, y pide los rangos
  con `src/ranks.js`: a Prime (`src/prime.js`, con el HTTP de Tauri) si hay token propio; si
  no, al servidor de rangos; y si no responde, a tracker.gg con caché y esperas.
- **El servidor** (`server/`) importa ese mismo `src/prime.js` y corre en una Raspberry.

---

## Rendimiento

La app corre a la vez que el juego, así que gasta lo mínimo. Medido con una partida
simulada de 60 mensajes por segundo, en ciclos reales de CPU (el contador normal de
Windows muestrea cada ~15 ms y con ráfagas tan cortas da cifras al azar):

| | 0.1 | 0.2 | 0.3 |
|---|---|---|---|
| **En la bandeja**: memoria (Administrador de tareas) | — | 74 MB | **4 MB** |
| **En la bandeja**: CPU grabando una partida | — | 0,5 % de un núcleo | **0,1 %** |
| Partida a la vista, con el turbo moviéndose | 10,5 % | 1,8 % (a saltos) | 4,8 % (fluido) |
| Memoria de vídeo | ~70 MB | 0 | 0 |

Y en una partida 1v1 **real** de 7 minutos (23-12-2026, i5-14600KF, `PacketSendRate=30`,
medido cada 2 s). El juego gastaba mientras tanto casi dos núcleos (184 %) y 6,5 GB:

| | CPU media | Memoria |
|---|---|---|
| Ventana a la vista en otro monitor | **2,6 % de un núcleo** (máximo 6,2 %) | 90 MB |
| En la bandeja | **0,1 % de un núcleo** (máximo 1,3 %, al leer el MMR) | 4-6 MB |

De dónde sale, por si se toca algo de esto:

- **En la bandeja no hay ventana.** Se destruye WebView2 entero y solo queda Rust grabando.
- **Nada de animaciones continuas.** Una sola obliga a redibujar a los hercios del monitor.
  El turbo va a ~30 pasos por segundo (`steps()`), y solo mientras cambia.
- **Los mensajes se agrupan en Rust** y se mandan 10, 4 o 1 vez por
  segundo. El socket se lee siempre al momento para no hacer esperar al juego.
- **Se descarta en Rust** (`recorder.rs`) lo que no se usa y los estados que ya tienen otro
  más nuevo detrás.
- **Cada tarjeta se repinta solo si cambia algo suyo**, y nada si nadie mira la ventana.
- **Sin aceleración por GPU** (`additionalBrowserArgs`): con tan poco que pintar gasta la
  misma CPU, y deja la gráfica entera para el juego.
- **Prioridad por debajo de lo normal**: si falta CPU, espera la app.

---

## Solución de problemas

- **El panel va a saltos o con retraso**: el juego guarda su propia copia de la configuración en
  `Documentos\My Games\Rocket League\TAGame\Config\TAStatsAPI.ini`. Con el juego cerrado,
  comprueba que ahí `PacketSendRate` también sea 30.
- **Página en blanco / sin datos del juego**: revisa que la Stats API esté activada
  (`DefaultStatsAPI.ini`) y que estés dentro de una partida.
- **"Se detectó un ingreso duplicado" en el juego**: el token de Prime es de tu
  cuenta principal. Usa uno de una cuenta secundaria (ver *Con tu propio token*).
- **En el perfil no sale el nivel ni la XP**: Prime solo los da de la cuenta del token.
- **Un jugador sale como "Sin datos de rango"**: Prime no lo conoce. En Switch es lo normal: casi
  ninguna cuenta se puede buscar.
- **El badge YOU está en el jugador equivocado**: haz clic en tu tarjeta para fijarte
  manualmente (se guarda).
- **El delta de MMR de la última partida tarda**: es normal, el MMR del juego se
  actualiza ~1 min después; aparece como `…` hasta entonces.

---

## Notas de Git

Se recomienda excluir (ya está en `.gitignore`): `node_modules/`, `dist/`, `*.zip`,
`vite.log`, `src-tauri/target/`.

La web de descarga está planificada en [docs/plan-pagina-web.md](docs/plan-pagina-web.md).
