# Plan: página de descarga de RL Match Pulse

Para hacerla en otra sesión. Datos comprobados el 22-12-2026; lo marcado con ⚠ hay que
volver a mirarlo o decidirlo antes de publicar.

## Resumen

- **Dónde:** `https://roypara.com/pulse/` (español) y `https://roypara.com/en/pulse/` (inglés).
  `/pulse`, `/rlpulse` y `/rl-match-pulse` están libres (dan 404). ⚠ Nombre por confirmar con Roy.
- **En qué repo:** `crazyro6/roypara.com`, no en este. Es una página más de esa web.
- **De dónde se descarga:** GitHub Releases de este repo.
- **Objetivo de la página:** que alguien que juega a Rocket League entienda en 5 segundos
  qué hace la app y la descargue. Un solo botón principal.

## Antes de publicar

En este orden. Sin los tres primeros, la página invita a instalar algo a medias.

1. **Probar la app con el juego real** y unir `prime-ranks` y `tauri` a `main`.
2. **Resolver de dónde salen los rangos para los demás.** Sin token de Prime, la app usa
   tracker.gg, que suele bloquear las consultas: quien la descargue vería "Sin perfil en
   tracker". Lo previsto es un servidor en el Synology que guarde el token y solo responda
   rangos. Mientras no exista, la página tiene que decirlo o esperar.
3. **Permiso de @steveloper** (Prime) para dar servicio a otras personas, y sus límites. Una
   página pública es bastante más que "unos amigos".
4. **Primera release** en GitHub (abajo).
5. ⚠ **Licencia:** el repo es público pero no tiene. Sin licencia nadie puede reutilizar el
   código legalmente. Decidir MIT u otra.

## Cómo está montada roypara.com

- Astro estático (`output: "static"`), CSS sin frameworks, pnpm, modo claro y oscuro.
- Se sirve con **Cloudflare Workers** (`wrangler.jsonc`, `assets.directory: ./dist`). El
  Worker solo atiende `/api/*`; lo demás son archivos.
- Español en `/` e inglés en `/en/`; textos en `src/i18n/ui.ts`. `trailingSlash: "ignore"`.
- `src/layouts/Layout.astro`, `Header.astro`, `Footer.astro` y `ThemeToggle.astro` se reutilizan.
- `src/lib/github.ts` ya consulta GitHub: mirar si sirve para leer la última release.
- `.github/workflows/rebuild.yml` ya recompila la web sola: ver cada cuánto.
- La portada ya tiene una tarjeta de este proyecto con `src/assets/rocket-league.png`.

**Decisión: página Astro nativa**, no una app compilada en `public/` como `/radar/`. Es
contenido estático: así hereda cabecera, idiomas, tema y sitemap, y no hay que copiar builds.

## La descarga

**Decisión: GitHub Releases.** Da historial de versiones, cuenta descargas y no mete binarios
en el repo de la web. El instalador (4 MB) también cabría en Cloudflare, cuyo máximo es
25 MiB por archivo; queda como plan B.

- Enlace fijo a la última versión, que no cambia al publicar otra:
  `https://github.com/crazyro6/Rocket-League-Live-Dashboard/releases/latest/download/RL-Match-Pulse-setup.exe`
- Para que funcione, el archivo tiene que llamarse **siempre igual, sin versión**. Tauri genera
  `RL Match Pulse_0.2.0_x64-setup.exe`: hay que renombrarlo al subirlo.
- La versión, la fecha y el tamaño se leen de la API de GitHub **al compilar** la web, con un
  texto de reserva si falla. Nunca desde el navegador del visitante (límite de peticiones por IP).
- Junto al archivo se sube su SHA-256.

### Automatizar la release (en este repo)

`.github/workflows/release.yml`, al subir una etiqueta `v*`:

1. `windows-latest`, Node 24 y Rust estable.
2. `npm ci`, `npm run lint`, `npm test`, `npm run app`.
3. Copiar el instalador como `RL-Match-Pulse-setup.exe` y generar el `.sha256`.
4. Crear la release con los dos archivos y las notas.
5. Avisar a `roypara.com` para que recompile, o esperar a su `rebuild.yml`.

La versión está en tres sitios que deben coincidir: `package.json`, `src-tauri/tauri.conf.json`
y `src-tauri/Cargo.toml`.

### El aviso de Windows

El instalador no está firmado y SmartScreen dirá "Windows protegió su PC". Si la página no lo
explica, mucha gente se irá ahí. Hay que ponerlo **junto al botón**, sin letra pequeña:

> Windows avisará de que no conoce al editor, porque la app no está firmada. Pulsa **Más
> información** y luego **Ejecutar de todas formas**. El código es público y puedes comprobarlo.

⚠ Mirar si compensa firmarla (certificado de pago, o programas para código abierto).

## Contenido, de arriba abajo

Textos orientativos: cortos, concretos y sin promesas que la app no cumpla.

### 1. Portada
- Logo y nombre.
- **Titular:** "Tu partida de Rocket League, en la otra pantalla."
- **Debajo:** "Marcador, rangos de todos los jugadores y tu MMR de la sesión, en directo. Gratis, para Windows."
- **Botón:** "Descargar para Windows" y, debajo, versión · 4 MB · Windows 10/11.
- Enlace secundario: "Ver el código en GitHub".
- **Imagen:** captura real de la app durante una partida. Es lo que más convence: grande y nítida.

### 2. Qué hace (tres bloques, cada uno con su recorte de la app)
- **Rangos de los seis.** Tier, división y MMR de cada jugador, sin salir de la partida.
- **Tu MMR, partida a partida.** Cuánto ganas o pierdes en cada una, con gráfica de la sesión.
- **Historial que se lleva solo.** Victorias, rachas, goles y MVPs. También si el rival abandona.

### 3. No le quita rendimiento al juego
Es la duda real de quien juega. Usar solo cifras medidas y decir cómo se midieron: ver
"Rendimiento" en el `README.md`. Repetir la medida **con el juego real** antes de publicarlas.

### 4. Cómo se pone en marcha (tres pasos numerados: aquí el orden importa)
1. Instala la app.
2. Activa la Stats API: en `TAGame\Config\DefaultStatsAPI.ini`, `PacketSendRate=30`.
3. Abre Rocket League y entra en una partida.

El paso 2 es el más difícil para alguien normal. ⚠ Valorar que lo haga la app con un botón
antes de publicar: quitaría la mayor causa de abandono.

### 5. Preguntas
- **¿Me pueden banear?** Lee la Stats API oficial del juego, en tu propio PC. No modifica el
  juego ni automatiza nada. ⚠ No prometer "imposible"; explicar cómo funciona.
- **¿Qué datos salen de mi PC?** Los identificadores de los jugadores de la partida, para
  consultar su rango. El historial se queda en tu PC. ⚠ Revisarlo cuando exista el servidor.
- **¿Funciona en Steam y Epic?** Sí, en PC. En consola no.
- **¿Es gratis?** Sí.
- **¿Cómo la cierro?** Al pulsar la X se queda junto al reloj; clic derecho y Salir.

### 6. Pie
Aviso de app no oficial, enlace al código, a la release anterior y a la portada de Roy.

## Marca

- **Logo:** `design/logo/` de este repo. `symbol.svg` (transparente), `symbol-mono.svg` (un
  color), `app-icon.svg` (con fondo) y `symbol-small.svg` para 24 px o menos.
- **Colores:** azul `#3b82f6`, naranja `#f59e0b`, noche `#0b0e14`. El naranja y el azul son los
  equipos: no usarlos de adorno.
- **Tipografía:** la de roypara.com (Hanken Grotesk). Bahnschrift solo sale en las capturas.
- **No usar** el logo, los coches ni imágenes oficiales de Rocket League.
- La [política de contenido de fans de Epic](https://www.epicgames.com/site/fan-art-policy)
  permite webs y apps gratuitas, exige un aviso concreto y prohíbe sugerir que Epic las avala.
  ⚠ Leerla entera y copiar el aviso literal. Las capturas enseñan los iconos de rango del juego.
- Sin anuncios ni donaciones: el uso comercial queda fuera de esa política.

## SEO y compartir

- `<title>`: "RL Match Pulse: rangos y MMR en directo para Rocket League".
- `og:image` propia de 1200×630 (la captura con el logo). Es lo que se verá en Discord, que es
  donde se va a compartir.
- `hreflang` entre español e inglés, sitemap (lo genera Astro) y datos `SoftwareApplication`.
- Actualizar la tarjeta del proyecto en la portada para que enlace a `/pulse/`.

## Pasos para esa sesión

1. Abrir `crazyro6/roypara.com`, leer `PRODUCT.md`, `Layout.astro` y `global.css`, y crear rama.
2. Sacar las capturas: abrir la app, Ajustes → Acerca de → modo demo, ventana de 1200×900.
   Con nombres falsos, nunca con jugadores reales.
3. Copiar el logo y crear `src/pages/pulse.astro` y `src/pages/en/pulse.astro` con un
   componente común y los textos en `src/i18n/ui.ts`.
4. Leer versión, fecha y tamaño de la última release al compilar, con reserva.
5. Tarjeta de la portada, `og:image`, sitemap y `llms.txt`.
6. Revisar en móvil (375 px), tablet y escritorio, en claro y oscuro, y con teclado.
7. `pnpm build`, vista previa y, con el visto bueno de Roy, publicar.

## Está terminada cuando

- [ ] El botón descarga el instalador de la última release desde un PC limpio.
- [ ] El instalador abre y la app funciona siguiendo **solo** lo que dice la página.
- [ ] Publicar una versión nueva no obliga a tocar la web a mano.
- [ ] Español e inglés completos, y se entiende en el móvil.
- [ ] Lighthouse de 95 o más en las cuatro categorías.
- [ ] El enlace pegado en Discord enseña título e imagen correctos.
- [ ] No hay cifras sin medir, ni promesas sobre baneos o rangos que no se cumplan.

## Más adelante

- **Actualizaciones automáticas** con el plugin `updater` de Tauri: necesita un par de claves
  (la privada, solo en los secretos de GitHub) y un `latest.json` en la release. Conviene
  tenerlo **antes** de repartirla mucho: quien instale una versión sin él tendrá que
  actualizar a mano.
- Página de novedades por versión.
- `winget install`.

## Fuentes

- [Límites de Cloudflare Workers](https://developers.cloudflare.com/workers/platform/limits/): 25 MiB por archivo estático.
- [Precios de Cloudflare Workers](https://developers.cloudflare.com/workers/platform/pricing/): las peticiones a archivos estáticos son gratis e ilimitadas.
- [Política de contenido de fans de Epic Games](https://www.epicgames.com/site/fan-art-policy).
- [Repo de roypara.com](https://github.com/crazyro6/roypara.com).
