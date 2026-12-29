// Escribe latest.json, lo que lee la app para actualizarse: node .github/latest.mjs <instalador>.sig
import { readFileSync, writeFileSync } from 'node:fs'

const { version, plugins } = JSON.parse(readFileSync('src-tauri/tauri.conf.json'))
const signature = readFileSync(process.argv[2], 'utf8').trim()

// Con otra clave, las apps instaladas rechazarían la actualización. Mejor no publicarla.
const keyId = (text) => Buffer.from(Buffer.from(text, 'base64').toString().split('\n')[1], 'base64').subarray(2, 10).toString('hex')
if (keyId(signature) !== keyId(plugins.updater.pubkey)) throw new Error('La firma no es de la clave de tauri.conf.json (pubkey)')

const url = `https://github.com/crazyro6/Rocket-League-Live-Dashboard/releases/download/v${version}/RL-Match-Pulse-setup.exe`
writeFileSync('latest.json', JSON.stringify({ version, platforms: { 'windows-x86_64': { signature, url } } }, null, 2))
