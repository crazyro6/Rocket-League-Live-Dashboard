// Escribe latest.json, lo que lee la app para actualizarse: node .github/latest.mjs <setup.exe.sig> <msi.sig>
// Cada app baja el instalador con el que se instaló; las anteriores al MSI solo conocen windows-x86_64.
import { readFileSync, writeFileSync } from 'node:fs'

const { version, plugins } = JSON.parse(readFileSync('src-tauri/tauri.conf.json'))

// Con otra clave, las apps instaladas rechazarían la actualización. Mejor no publicarla.
const keyId = (text) => Buffer.from(Buffer.from(text, 'base64').toString().split('\n')[1], 'base64').subarray(2, 10).toString('hex')

const platform = (file, name) => {
  const signature = readFileSync(file, 'utf8').trim()
  if (keyId(signature) !== keyId(plugins.updater.pubkey)) throw new Error(`La firma de ${name} no es de la clave de tauri.conf.json (pubkey)`)
  return { signature, url: `https://github.com/crazyro6/rl-match-pulse/releases/download/v${version}/${name}` }
}

const setup = platform(process.argv[2], 'RL-Match-Pulse-setup.exe')
const msi = platform(process.argv[3], 'RL-Match-Pulse.msi')
writeFileSync('latest.json', JSON.stringify({ version, platforms: { 'windows-x86_64': setup, 'windows-x86_64-nsis': setup, 'windows-x86_64-msi': msi } }, null, 2))
