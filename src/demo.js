// Demo mode (?demo): a fake Stats API + fake tracker.gg profiles, entirely
// client-side. It emits the same messages as the game, so the real App logic
// (history, MMR deltas, feed, me-detection) runs untouched. Needs no backend.

export const DEMO = typeof location !== 'undefined' && new URLSearchParams(location.search).has('demo')

const NAMES = ['Nova', 'Kairo', 'Zephyr', 'Mako', 'Vex', 'Orbit', 'Pixel', 'Rune', 'Axiom', 'Blitz']
const ME = 'RocketFan'
const TIERS = ['Bronze', 'Silver', 'Gold', 'Platinum', 'Diamond', 'Champion', 'Grand Champion']
const PLAYLIST_BY_SIZE = { 2: 10, 4: 11, 6: 13 }

const hash = (s) => [...s].reduce((h, c) => (h * 31 + c.charCodeAt(0)) >>> 0, 7)
const ratings = { [ME]: { 10: 640, 11: 1015, 13: 880 } } // mutable: the demo user's MMR
const rating = (name, pid) => ratings[name]?.[pid] ?? 300 + ((hash(name + pid) % 1400))

export function demoProfile(name) {
  const seg = (pid) => {
    const r = rating(name, pid)
    const ti = Math.min(6, Math.floor(r / 230))
    const di = Math.floor(r / 77) % 3
    return {
      type: 'playlist',
      attributes: { playlistId: pid },
      stats: {
        tier: { value: ti * 3 + di + 1, metadata: { name: `${TIERS[ti]} ${['I', 'II', 'III'][di]}` } },
        division: { metadata: { name: `Division ${['I', 'II', 'III', 'IV'][hash(name) % 4]}` } },
        rating: { value: r },
      },
    }
  }
  const h = hash(name)
  return {
    platformInfo: { platformUserHandle: name },
    segments: [
      seg(10), seg(11), seg(13),
      { type: 'overview', stats: { wins: { displayValue: String(200 + (h % 3000)) }, goals: { displayValue: String(500 + (h % 9000)) }, goalShotRatio: { displayValue: String(20 + (h % 20)) } } },
    ],
  }
}

// The Profile tab.
export const demoFullProfile = (name = ME) => ({
  playerId: `demo|${name}`, name, club: { name: 'Demo Club', tag: 'DEMO' },
  stats: { Wins: 1284, Goals: 3127, Assists: 1206, Saves: 2894, Shots: 7010, MVPs: 455 },
  reward: { level: 3, wins: 6 },
  modes: [
    // Los tres de siempre, igual que en su tarjeta.
    ...demoProfile(name).segments.filter((s) => s.type === 'playlist').map(({ attributes, stats }, i) => ({
      playlist: attributes.playlistId, tier: stats.tier.value, rank: stats.tier.metadata.name, division: stats.division.metadata.name.replace('Division ', ''),
      mmr: stats.rating.value, matches: [38, 126, 54][i], streak: [3, -2, 1][i],
    })),
    ...[[61, 12, 'IV', 9, 1], [27, 10, 'I', 0, -1], [28, 11, 'II', 12, 4], [29, 9, 'III', 0, 1], [30, 12, 'I', 3, -3], [63, 0, null, 2, 1], [0, 0, null, 0, 1]].map(([playlist, tier, division, matches, streak]) => ({
      playlist, tier, division, matches, streak, rank: tier && `${TIERS[Math.floor((tier - 1) / 3)]} ${['I', 'II', 'III'][(tier - 1) % 3]}`, mmr: tier ? 130 + tier * 55 : 600,
    })),
  ],
})

// 40 made-up sessions over the last ~11 weeks, always the same ones.
export function demoSessions() {
  let seed = 11
  const rnd = () => (seed = (seed * 16807) % 2147483647) / 2147483647
  const mmr = { 10: 610, 11: 940, 13: 850 }
  const sessions = []
  const today = new Date().setHours(0, 0, 0, 0)
  for (let daysAgo = 78; daysAgo > 0; daysAgo -= 1 + Math.floor(rnd() * 3)) {
    let time = today - daysAgo * 86400000 + (17 + rnd() * 5) * 3600000
    const id = Math.round(time)
    const form = rnd() * 0.36 + 0.35 // chance of winning today
    const track = {}
    const matches = []
    for (let n = 3 + Math.floor(rnd() * 9); n > 0; n--) {
      const playlistId = [11, 11, 11, 13, 10][Math.floor(rnd() * 5)]
      const won = rnd() < form
      const delta = (won ? 1 : -1) * (7 + Math.floor(rnd() * 5))
      const loser = Math.floor(rnd() * 4)
      const score = [loser + 1 + Math.floor(rnd() * 3), loser]
      const startedAt = Math.round(time)
      const endedAt = Math.round(time + (5 + rnd() * 3) * 60000)
      track[playlistId] ||= { start: mmr[playlistId], current: 0 }
      mmr[playlistId] += delta
      track[playlistId].current = mmr[playlistId]
      matches.push({
        id: `${endedAt}`, startedAt, endedAt, playlistId, result: won ? 'W' : 'L', blueScore: score[won ? 0 : 1], orangeScore: score[won ? 1 : 0], mmr: mmr[playlistId], mmrDelta: delta,
        stats: { goals: Math.floor(rnd() * 3), assists: Math.floor(rnd() * 2), saves: Math.floor(rnd() * 3), shots: 2 + Math.floor(rnd() * 3), score: 300, demos: Math.floor(rnd() * 2), mvps: won && rnd() < 0.5 ? 1 : 0 },
      })
      time = endedAt + (1 + rnd() * 4) * 60000
    }
    sessions.push({ id, startedAt: id, endedAt: matches.at(-1).endedAt, mmr: track, matches })
  }
  return sessions
}

let ctl = null // set while a stream is open; the panel buttons call into it
export const demo = {
  newMatch: (size) => ctl?.newMatch(size),
  goal: (team) => ctl?.goal(team),
  stat: (name) => ctl?.stat(name),
  end: () => ctl?.end(),
  leave: () => ctl?.leave(),
}

// -> stop()
export function startDemo(onMessage) {
  let timer = null
  let st = null // current match state, null between matches

  const send = (Event, Data) => onMessage({ Event, Data })
  const team = (t) => st.players.filter((p) => p.TeamNum === t)

  const snapshot = () => {
    const boostPhase = Date.now() / 700
    send('UpdateState', {
      MatchGuid: st.guid,
      Players: st.players.map((p) => ({
        ...p,
        // Boost is only sent for your own team (spectator field).
        Boost: p.TeamNum === 0 ? Math.round(50 + 50 * Math.sin(boostPhase + p.Name.length)) : undefined,
      })),
      Game: {
        Teams: [{ Name: 'Blue', TeamNum: 0, Score: st.score[0] }, { Name: 'Orange', TeamNum: 1, Score: st.score[1] }],
        TimeSeconds: st.time,
        bOvertime: false,
        Arena: 'Cosmic_Night_P',
        bHasTarget: true,
        Target: { Name: ME },
        bHasWinner: false,
      },
    })
  }

  const newMatch = (size = 4) => {
    if (st) leave()
    const per = size / 2
    const pool = [...NAMES].sort(() => Math.random() - 0.5)
    const mk = (Name, TeamNum) => ({ Name, PrimaryId: `Epic|${Name}|0`, TeamNum, Score: 0, Goals: 0, Assists: 0, Saves: 0, Shots: 0, Touches: 0, Demos: 0 })
    st = {
      guid: `demo-${Date.now()}`,
      size,
      score: [0, 0],
      time: 300,
      players: [
        mk(ME, 0),
        ...pool.slice(0, per - 1).map((n) => mk(n, 0)),
        ...pool.slice(per - 1, size - 1).map((n) => mk(n, 1)),
      ],
    }
    send('MatchCreated', { MatchGuid: st.guid })
    send('MatchInitialized', { MatchGuid: st.guid })
    send('RoundStarted', { MatchGuid: st.guid })
  }

  const goal = (t) => {
    if (!st) return
    const scorer = team(t)[Math.floor(Math.random() * team(t).length)]
    const mate = team(t).find((p) => p !== scorer && Math.random() < 0.6)
    st.score[t]++
    scorer.Goals++; scorer.Shots++; scorer.Score += 100
    if (mate) { mate.Assists++; mate.Score += 50 }
    send('GoalScored', {
      MatchGuid: st.guid,
      GoalSpeed: 60 + Math.random() * 90,
      Scorer: { Name: scorer.Name, TeamNum: t },
      Assister: mate ? { Name: mate.Name, TeamNum: t } : { Name: '' },
    })
  }

  const stat = (EventName) => {
    if (!st) return
    const p = st.players[Math.floor(Math.random() * st.players.length)]
    let second
    if (EventName === 'Demolish') {
      const foes = st.players.filter((x) => x.TeamNum !== p.TeamNum)
      second = foes[Math.floor(Math.random() * foes.length)]
      p.Demos++; p.Score += 20
    } else {
      p.Saves++; p.Score += 50
    }
    send('StatfeedEvent', {
      EventName,
      MainTarget: { Name: p.Name, TeamNum: p.TeamNum },
      SecondaryTarget: second ? { Name: second.Name, TeamNum: second.TeamNum } : { Name: '' },
    })
  }

  // Ends the match and, like the real game, updates the demo user's MMR
  // only later (the app has to poll for it).
  const end = () => {
    if (!st) return
    if (st.score[0] === st.score[1]) goal(0) // RL never ties
    const winner = st.score[0] > st.score[1] ? 0 : 1
    send('MatchEnded', { MatchGuid: st.guid, WinnerTeamNum: winner })
    const pid = PLAYLIST_BY_SIZE[st.size]
    // Mostly ranked-sized swings; the odd casual game changes nothing.
    const change = Math.random() < 0.15 ? 0 : (winner === 0 ? 1 : -1) * (8 + Math.floor(Math.random() * 6))
    setTimeout(() => { ratings[ME][pid] += change }, 4000)
    send('MatchDestroyed', { MatchGuid: st.guid })
    st = null
  }

  const leave = () => {
    if (!st) return
    send('MatchDestroyed', { MatchGuid: st.guid })
    st = null
  }

  ctl = { newMatch, goal, stat, end, leave }

  let tick = 0
  timer = setInterval(() => {
    if (!st) return
    if (++tick % 4 === 0 && st.time > 0) st.time-- // 250ms ticks -> 1s
    snapshot()
  }, 250)

  send('Connected')
  newMatch(4)
  return () => {
    clearInterval(timer)
    ctl = null
  }
}
