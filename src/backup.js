import { LANGS, getLang, setLang } from './i18n.js'
import { chooseMe, getChosenMe } from './live.js'
import { getChosenPlayer, setChosenPlayer } from './profile.js'
import { cleanSettings, getSettings, setSettings } from './settings.js'

// Los ajustes que van en la copia de seguridad, junto al historial y los favoritos (core/src/history.rs).
// Fuera quedan el token de Prime, que es una contraseña, y lo que es de este PC: el puerto (tiene
// que coincidir con el del juego), el arranque con Windows y el sitio de la ventana.
export const settingsToExport = () => ({
  lang: getLang(),
  app: { ...getSettings(), statsPort: undefined },
  me: getChosenMe(),
  player: getChosenPlayer(),
})

const isId = (id) => typeof id === 'string' && /^[a-z\d]{2,12}\|[\w-]{1,64}\|\d{1,2}$/i.test(id)
const isName = (name) => typeof name === 'string' && name.length > 0 && name.length <= 64

// Cómo quedaría todo con los del archivo. Lo que no traiga, o no se entienda, sigue como está.
function merged(saved) {
  const now = settingsToExport()
  const player = isId(saved.player?.primaryId) && isName(saved.player.name) ? saved.player : now.player
  return {
    lang: LANGS.some(([lang]) => lang === saved.lang) ? saved.lang : now.lang,
    app: cleanSettings({ ...getSettings(), ...saved.app, statsPort: getSettings().statsPort }),
    me: isId(saved.me) ? saved.me : now.me,
    player: player && { primaryId: player.primaryId, name: player.name, platform: typeof player.platform === 'string' ? player.platform : undefined },
  }
}

// -> ponerlos, o null si no trae ninguno (hasta la 0.6.0) o ya están todos puestos.
export function settingsToImport(saved) {
  if (!saved || typeof saved !== 'object') return null
  const next = merged(saved)
  if (JSON.stringify(next) === JSON.stringify(merged({}))) return null
  return () => {
    setLang(next.lang)
    setSettings(next.app)
    chooseMe(next.me)
    if (next.player) setChosenPlayer(next.player)
  }
}
