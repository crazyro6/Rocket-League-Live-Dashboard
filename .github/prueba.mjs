import { readFileSync, writeFileSync, existsSync, rmSync } from 'node:fs'
import { execFileSync, spawn } from 'node:child_process'
import { createServer } from 'node:http'
import { join } from 'node:path'
import assert from 'node:assert/strict'
const sleep = (ms) => new Promise((r) => setTimeout(r, ms))
if (process.argv[2] === 'config') {
  const c = JSON.parse(readFileSync('src-tauri/tauri.conf.json'))
  const w = c.app.windows[0]
  w.additionalBrowserArgs += ' --remote-debugging-port=9222'
  for (const [name, version] of [['nueva', '99.0.0'], ['vieja', '0.6.0']]) {
    writeFileSync(`${name}.json`, JSON.stringify({ version, app: { windows: [w] }, bundle: { createUpdaterArtifacts: true },
      plugins: { updater: { ...c.plugins.updater, pubkey: readFileSync('k.key.pub', 'utf8').trim(), endpoints: ['http://127.0.0.1:8099/latest.json'], dangerousInsecureTransportProtocol: true } } }))
  }
  process.exit()
}
const { chromium } = await import('playwright-core')
const ps = (cmd) => execFileSync('pwsh', ['-NoProfile', '-Command', cmd], { encoding: 'utf8' }).trim()
const exe = join(process.env.LOCALAPPDATA, 'RL Match Pulse', 'rl-match-pulse.exe')
const info = () => ps(`Get-CimInstance Win32_Process -Filter "Name='rl-match-pulse.exe'" | % { "$($_.ProcessId)|$($_.CommandLine)" }`)
const desktop = join(ps("[Environment]::GetFolderPath('Desktop')"), 'RL Match Pulse.lnk')

const good = readFileSync('nueva.exe')
const sig = readFileSync('nueva.sig', 'utf8').trim()
let bad = true
createServer(async (req, res) => {
  if (req.url === '/latest.json') return res.end(JSON.stringify({ version: '99.0.0', platforms: { 'windows-x86_64': { signature: sig, url: 'http://127.0.0.1:8099/x.exe' } } }))
  const body = Buffer.from(good)
  if (bad) body[body.length - 1] ^= 1
  res.setHeader('Content-Length', body.length)
  for (let i = 0; i < 20; i++) { res.write(body.subarray(Math.floor(i * body.length / 20), Math.floor((i + 1) * body.length / 20))); await sleep(100) }
  res.end()
}).listen(8099)

execFileSync('vieja.exe', ['/S'])
assert.match(ps(`(Get-Item '${exe}').VersionInfo.ProductVersion`), /^0\.6\.0/)
console.log('acceso directo tras instalar:', existsSync(desktop))
rmSync(desktop, { force: true }) // el usuario lo borró
spawn(exe, ['--minimized'], { detached: true, stdio: 'ignore' }).unref() // como al arrancar con Windows
await sleep(8000)
spawn(exe, [], { detached: true, stdio: 'ignore' }).unref() // la abre desde el acceso directo
await sleep(6000)
const before = info(); console.log('antes', before)
const connect = async () => {
  for (let i = 0; i < 60; i++) { try { const b = await chromium.connectOverCDP('http://127.0.0.1:9222'); const p = b.contexts()[0]?.pages()[0]; if (p) return [b, p]; await b.close() } catch {} await sleep(1000) }
  throw new Error('sin CDP')
}
let [browser, page] = await connect()
await page.evaluate(() => { localStorage.setItem('lang', 'es'); localStorage.setItem('rl-update', JSON.stringify({ at: Date.now(), version: '99.0.0' })); localStorage.setItem('marca', 'sigue') })
await page.reload()
const button = page.locator('.notice.update button').first()
await button.waitFor(); await page.screenshot({ path: '1-aviso.png' })
await button.click()
await page.waitForFunction(() => /\d+ ?%/.test(document.querySelector('.notice.update')?.textContent) && !/ 0 ?%|…0/.test(document.querySelector('.notice.update').textContent))
console.log(await page.locator('.notice.update').textContent()); await page.screenshot({ path: '2-bajando.png' })
await page.waitForFunction(() => /signature|firma/i.test(document.querySelector('.notice.update')?.textContent), null, { timeout: 30000 })
console.log('archivo alterado:', await page.locator('.notice.update').textContent()); await page.screenshot({ path: '3-error.png' })
assert.equal(info(), before)
bad = false
const t0 = Date.now()
await button.click()
let windows = new Set()
let after = ''
for (let i = 0; i < 60; i++) {
  const w = ps("Get-Process | ? { $_.MainWindowTitle } | % { \"$($_.ProcessName): $($_.MainWindowTitle)\" }"); w.split('\n').forEach((x) => windows.add(x.trim()))
  after = info()
  if (after && after.split('|')[0] !== before.split('|')[0]) break
  await sleep(500)
}
console.log('reabierta en', Date.now() - t0, 'ms:', after, '\nventanas vistas:', [...windows])
assert.ok(after && after !== before)
assert.doesNotMatch(after, /--minimized/)
assert.match(ps(`(Get-Item '${exe}').VersionInfo.ProductVersion`), /^99\.0\.0/)
await browser.close().catch(() => {})
await sleep(5000);
[browser, page] = await connect()
await sleep(2000)
console.log(await page.evaluate(() => [localStorage.getItem('marca'), document.visibilityState, document.querySelector('.notice.update')?.textContent ?? 'sin aviso']))
assert.equal(await page.evaluate(() => localStorage.getItem('marca')), 'sigue')
assert.notEqual(ps("(Get-Process rl-match-pulse).MainWindowHandle"), '0')
assert.equal(existsSync(desktop), false, 'ha vuelto a poner el acceso directo')
await page.screenshot({ path: '4-despues.png' })
console.log(ps("Get-ItemProperty HKCU:\\Software\\Microsoft\\Windows\\CurrentVersion\\Uninstall\\* | ? DisplayName -like 'RL Match*' | % { $_.DisplayName + ' ' + $_.DisplayVersion }"))
ps('Stop-Process -Name rl-match-pulse')
process.exit()
