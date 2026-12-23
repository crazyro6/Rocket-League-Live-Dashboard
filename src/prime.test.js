// node --test
import test from 'node:test'
import assert from 'node:assert/strict'
import { getPrimeProfile, skillsProfile } from './prime.js'

const api = { token: 't' }

const calls = []
const reply = (routes) => {
  calls.length = 0
  globalThis.fetch = async (url, opts) => {
    const service = new URL(url).pathname.slice(1)
    const req = JSON.parse(opts.body)
    calls.push([service, req])
    const route = routes[service] ?? [500, {}]
    const [status, body] = typeof route === 'function' ? route(req) : route
    return new Response(JSON.stringify(body), { status })
  }
}
const skillCall = () => calls.findLast(([s]) => s === 'Skills/GetPlayerSkill')[1]
const skill = { Playlist: 11, Tier: 16, Division: 2, MMR: 51.75 }
const ok = [200, { Result: { Skills: [skill] } }]

test('tiers, divisions and MMR', () => {
  const stats = (Tier, Division = 0) => skillsProfile([{ ...skill, Tier, Division }]).segments[0].stats
  const name = (tier) => stats(tier).tier.metadata.name
  assert.deepEqual([0, 1, 8, 18, 21, 22, 23].map(name),
    ['Unranked', 'Bronze I', 'Gold II', 'Champion III', 'Grand Champion III', 'Supersonic Legend', 'Tier 23'])
  assert.equal(stats(16, 2).division.metadata.name, 'Division III')
  assert.equal(stats(0).division, undefined)
  assert.equal(stats(16).rating.value, 1135)
})

test('Epic players go straight to the skill lookup', async () => {
  reply({ 'Skills/GetPlayerSkill': ok })
  const p = await getPrimeProfile('Epic|abc|0', 'x', api)
  assert.equal(p.segments[0].attributes.playlistId, 11)
  assert.deepEqual(calls[0], ['Skills/GetPlayerSkill', { PlayerID: 'Epic|abc|0' }])
  assert.equal(p.segments.length, 1) // career stats failed (500): the rank still shows
})

test('career stats are added once and reused by the MMR polling', async () => {
  const values = { Wins: '3272', Goals: '9048', Shots: '19126' }
  reply({ 'Skills/GetPlayerSkill': ok, 'Stats/GetStatLeaderboardValueForUser': ({ Stat }) => [200, { Result: { bHasValue: true, Value: values[Stat] } }] })
  for (let i = 0; i < 2; i++) {
    const p = await getPrimeProfile('Epic|career|0', 'x', api)
    const { wins, goals, goalShotRatio } = p.segments.find((s) => s.type === 'overview').stats
    assert.deepEqual([wins, goals, goalShotRatio].map((s) => s.displayValue), ['3,272', '9,048', '47.3'])
  }
  assert.equal(calls.length, 2 + 3)
})

test('other platforms resolve by linked ID, never by name alone', async () => {
  const user = (AccountID, steam) => ({ AccountID, LinkedAccounts: [{ IdentityProvider: 'Steam', AccountID: steam }] })
  reply({ 'Resolver/SearchUsers': [200, { Result: { Users: [user('wrong', '1'), user('right', '2')] } }], 'Skills/GetPlayerSkill': ok })
  await getPrimeProfile('Steam|2|0', 'Same', api)
  assert.deepEqual(skillCall(), { PlayerID: 'Epic|right|0' })
  // Not in the search results: ask by platform ID; an empty answer is "not found".
  await getPrimeProfile('Steam|3|0', 'Same', api)
  assert.deepEqual(skillCall(), { PlayerID: 'Steam|3|0' })
  reply({ 'Resolver/SearchUsers': [200, { Result: { Users: [] } }], 'Skills/GetPlayerSkill': [200, { Result: { Skills: [] } }] })
  await assert.rejects(getPrimeProfile('Steam|3|0', 'Same', api), { status: 404 })
})

test('Switch players that the search misses are not found, without asking by ID', async () => {
  reply({ 'Resolver/SearchUsers': [200, { Result: { Users: [] } }] })
  await assert.rejects(getPrimeProfile('Switch|4|0', 'x', api), { status: 404 })
  assert.equal(calls.length, 1)
})

test('errors keep a useful status, also inside HTTP 200', async () => {
  const err = (Type) => ({ Error: { Type, Message: '' } })
  for (const [http, type, status] of [[200, 'InvalidPlayer', 404], [200, 'TimedOut', 502], [403, 'AccessExpired', 403], [429, 'X', 502]]) {
    reply({ 'Skills/GetPlayerSkill': [http, err(type)] })
    await assert.rejects(getPrimeProfile('Epic|abc|0', 'x', api), { status })
  }
})
