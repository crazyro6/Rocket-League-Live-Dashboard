// node --test
import test from 'node:test'
import assert from 'node:assert/strict'
import { getPrimeProfile, toProfile } from './prime.js'

const calls = []
const reply = (routes) => {
  calls.length = 0
  globalThis.fetch = async (url, opts) => {
    const service = new URL(url).pathname.slice(1)
    calls.push([service, JSON.parse(opts.body)])
    const [status, body] = routes[service]
    return new Response(JSON.stringify(body), { status })
  }
}
const skill = { Playlist: 11, Tier: 16, Division: 2, MMR: 51.75 }
const ok = [200, { Result: { Skills: [skill] } }]

test('tiers, divisions and MMR', () => {
  const stats = (Tier, Division = 0) => toProfile([{ ...skill, Tier, Division }]).segments[0].stats
  const name = (tier) => stats(tier).tier.metadata.name
  assert.deepEqual([0, 1, 8, 18, 21, 22, 23].map(name),
    ['Unranked', 'Bronze I', 'Gold II', 'Champion III', 'Grand Champion III', 'Supersonic Legend', 'Tier 23'])
  assert.equal(stats(16, 2).division.metadata.name, 'Division III')
  assert.equal(stats(0).division, undefined)
  assert.equal(stats(16).rating.value, 1135)
})

test('Epic players go straight to the skill lookup', async () => {
  reply({ 'Skills/GetPlayerSkill': ok })
  const p = await getPrimeProfile('Epic|abc|0', 'x')
  assert.equal(p.segments[0].attributes.playlistId, 11)
  assert.deepEqual(calls, [['Skills/GetPlayerSkill', { PlayerID: 'Epic|abc|0' }]])
})

test('other platforms resolve by linked ID, never by name alone', async () => {
  const user = (AccountID, steam) => ({ AccountID, LinkedAccounts: [{ IdentityProvider: 'Steam', AccountID: steam }] })
  reply({ 'Resolver/SearchUsers': [200, { Result: { Users: [user('wrong', '1'), user('right', '2')] } }], 'Skills/GetPlayerSkill': ok })
  await getPrimeProfile('Steam|2|0', 'Same')
  assert.deepEqual(calls[1][1], { PlayerID: 'Epic|right|0' })
  // Not in the search results: ask by platform ID; an empty answer is "not found".
  await getPrimeProfile('Steam|3|0', 'Same')
  assert.deepEqual(calls.at(-1)[1], { PlayerID: 'Steam|3|0' })
  reply({ 'Resolver/SearchUsers': [200, { Result: { Users: [] } }], 'Skills/GetPlayerSkill': [200, { Result: { Skills: [] } }] })
  await assert.rejects(getPrimeProfile('Steam|3|0', 'Same'), { status: 404 })
})

test('errors keep a useful status, also inside HTTP 200', async () => {
  const err = (Type) => ({ Error: { Type, Message: '' } })
  for (const [http, type, status] of [[200, 'InvalidPlayer', 404], [200, 'TimedOut', 502], [403, 'AccessExpired', 403], [429, 'X', 502]]) {
    reply({ 'Skills/GetPlayerSkill': [http, err(type)] })
    await assert.rejects(getPrimeProfile('Epic|abc|0', 'x'), { status })
  }
})
