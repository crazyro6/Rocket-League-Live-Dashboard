// node --test
import test from 'node:test'
import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'

globalThis.document = { documentElement: {} }
const { LANGS, setLang, textsOf } = await import('./i18n.js')
const { OVERLAY_TEXTS } = await import('./overlayModel.js')

test('Rust gets every text it writes on the overlay, in both languages', () => {
  const rust = ['overlay', 'game'].map((name) => readFileSync(new URL(`../core/src/${name}.rs`, import.meta.url), 'utf8')).join('')
  const used = rust.match(/(?<=")(card|feed|ov|prof|result|session|stat)\.\w+(?=")/g)
  assert.deepEqual([...new Set(used)].sort(), OVERLAY_TEXTS)
  for (const [lang] of LANGS) {
    setLang(lang)
    assert.ok(Object.values(textsOf(OVERLAY_TEXTS)).every(Boolean), lang)
  }
  assert.equal(textsOf(['feed.goal'])['feed.goal'], '{name} scored')
})
