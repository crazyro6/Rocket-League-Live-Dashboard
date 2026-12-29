import { useState, useEffect, useRef } from 'react'
import { Channel, invoke } from '@tauri-apps/api/core'
import './App.css'
import Scoreboard from './components/Scoreboard'
import PlayerCard from './components/PlayerCard'
import Session from './components/Session'
import Feed from './components/Feed'
import History from './components/History'
import Profile from './components/Profile'
import Settings from './components/Settings'
import DemoPanel from './components/DemoPanel'
import { DEMO, startDemo, demoProfile } from './demo'
import { t, useLang } from './i18n'
import { useSettings, pushPrefs } from './settings'
import { PLAYLISTS, addMatch, getSession, readMmr, resetSession, touchSession } from './session'
import { loaded, saved } from './sessions'
import { checkOnOpen, useUpdate } from './updates'
import { closeWelcome, useWelcomeStep } from './welcome'
import Welcome from './components/Welcome'
import UpdateNotice from './components/UpdateNotice'
import { lookupRanks, rememberMe } from './ranks'
import { skillsProfile } from './prime'
import { isBotId } from './match'
import { feedOverlay, overlayGoal, refreshOverlay, startOverlay } from './overlay'

// StatfeedEvent names we surface in the live feed (keyed lowercase). Goals are
// handled via the richer GoalScored event; assists/shots/etc. are too noisy.
const STATFEED_FEED = {
  demolish: { icon: '💥', key: 'feed.demolish' },
  save: { icon: '🧤', key: 'feed.save' },
  epicsave: { icon: '🔥', key: 'feed.epicsave' },
  savior: { icon: '🦸', key: 'feed.savior' },
  playmaker: { icon: '🎯', key: 'feed.playmaker' },
  hattrick: { icon: '🎩', key: 'feed.hattrick' },
  mvp: { icon: '🏆', key: 'feed.mvp' },
}

const readSaved = (key) => {
  if (DEMO) return ''
  try { return localStorage.getItem(key) || '' } catch { return '' }
}
const save = (key, value) => {
  if (DEMO) return
  try { localStorage.setItem(key, value) } catch { /* ignore persistence failures */ }
}
const ME_MANUAL = 'rl-me-primary-id' // "This is me", chosen by the user
const ME_LAST = 'rl-last-me'         // last automatic detection

// The bars glide from one reading to the next in ~30 steps a second. A continuous
// transition looks the same and costs three times as much: it redraws at the
// monitor's rate. The glide is short because all of it is delay on top of the reading's.
// The last one, one reading per second, just jumps.
const BOOST_MOTION = { smooth: 'transform 100ms steps(3)', balanced: 'transform 100ms steps(3)', saver: 'none' }

function App() {
  const [view, setView] = useState('match') // match | profile | history | settings
  const [settingsSection, setSettingsSection] = useState('general')
  const [viewed, setViewed] = useState(null) // otro jugador, en la pestaña Perfil
  const show = (v, section = 'general') => { setSettingsSection(section); setViewed(null); setView(v) }
  const [changePlayer] = useState(() => () => show('settings', 'profile'))
  const [openProfile] = useState(() => (who) => { setViewed(who); setView('profile') }) // stable, for memo
  const [matchData, setMatchData] = useState(null)
  const [connected, setConnected] = useState(false)
  const [playing, setPlaying] = useState(false)
  const [debugInfo, setDebugInfo] = useState([])
  const [trackerProfiles, setTrackerProfiles] = useState({})
  // Coarse clock so "pending MMR" expiry and the rate-limit notice refresh.
  const lang = useLang() // re-render on language change
  const [now, setNow] = useState(() => Date.now())
  useEffect(() => {
    const t = setInterval(() => setNow(Date.now()), 15000)
    return () => clearInterval(t)
  }, [])
  // Timestamp until which tracker.gg is rate-limiting us (0 = fine).
  const [trackerLimitedUntil, setTrackerLimitedUntil] = useState(0)
  const [primeError, setPrimeError] = useState('') // why Prime refused us ('' = fine)
  const settings = useSettings()
  const update = useUpdate()
  const welcomeStep = useWelcomeStep()
  useEffect(() => { if (!DEMO) checkOnOpen() }, [])
  useEffect(() => {
    pushPrefs()
    refreshOverlay()
    document.addEventListener('visibilitychange', pushPrefs)
    return () => document.removeEventListener('visibilitychange', pushPrefs)
  }, [settings, lang])
  // Playlist shown in the rank cards: the one auto-detected from the player
  // count, unless the user picked another tab for this match.
  const [detectedPlaylistId, setDetectedPlaylistId] = useState(null)
  const [playlistPick, setPlaylistPick] = useState(null)
  // Live match event feed (goals, saves, demos…). Ephemeral, not persisted.
  const [eventFeed, setEventFeed] = useState([])

  // Identity of "me" (the local user) — drives W/L perspective and the YOU badge.
  // myPrimaryId is the resolved identity (auto-detected or manually set).
  // manualMeRef holds an explicit user override (persisted), read by the match loop.
  const [myPrimaryId, setMyPrimaryId] = useState(() => readSaved(ME_MANUAL) || readSaved(ME_LAST))
  const manualMeRef = useRef(null)
  if (manualMeRef.current === null) manualMeRef.current = readSaved(ME_MANUAL)

  const handleSelectMe = (primaryId) => {
    if (!primaryId) return
    manualMeRef.current = primaryId
    setMyPrimaryId(primaryId)
    save(ME_MANUAL, primaryId)
  }

  const [openHistory] = useState(() => () => setView('history')) // stable, for memo

  const forgetMe = () => {
    manualMeRef.current = ''
    try {
      localStorage.removeItem(ME_MANUAL)
      localStorage.removeItem(ME_LAST)
    } catch { /* ignore */ }
  }

  const addDebugInfo = (msg) => {
    setDebugInfo(prev => [...prev.slice(-6), `${new Date().toLocaleTimeString()}: ${msg}`])
  }

  // The match loop: turns the game's messages into the screen and the session.
  // Rust records them all the time (src-tauri/src/recorder.rs). When this window opens
  // it first gets what was recorded, each message with the time it really happened
  // (`at`) and `old` if a previous window already dealt with it: those rebuild the
  // match on screen but must not be counted again.
  useEffect(() => {
    let isMounted = true
    let trackedPlayerPrimaryId = ''
    let trackedPlayerName = ''
    let trackedTeamNum = null

    // --- Main-user MMR session tracking ---
    let mainUserIdentifier = ''
    let mainUserPlatform = ''
    // Seed the playlist from the restored session so a reopened window keeps
    // tracking the same one.
    let activePlaylistId = getSession().mmrActivePlaylist
    let pollTimer = null
    let pollDeadline = 0                 // keep polling MMR until this timestamp
    let feedSeq = 0                      // monotonic id for live feed entries

    // --- Current match ---
    let latestStateData = null
    let latestStateAt = 0
    let inMatch = false                  // for the overlay: nothing to show in the menus
    let firstStateAt = 0
    let currentMatchKey = ''
    let lastMatchSignature = ''
    let matchStartedAt = 0
    let matchSeenAt = 0                  // for matches joined halfway, with no RoundStarted
    let roundStarted = false
    let matchOutcomeRecorded = false
    let peakBlue = 0
    let peakOrange = 0
    let hadOpposingTeams = false
    let lastKnownWinner = null
    let maxPlayerCountThisMatch = 0      // robust playlist detection (immune to leavers)

    // --- Rank lookups ---
    const fetchedSet = new Set()         // pid → resolved this match (profile or 404)
    const inflight = new Set()           // pid → fetch currently in flight
    const nextTry = new Map()            // pid → earliest time to retry after a failure
    let gate = 0                         // earliest time for the NEXT lookup of any player
    let lookupTimer = null
    const TRACKER_SPACING_MS = DEMO ? 0 : 4000

    // Only the newest state is ever painted, and none while nobody can see it.
    let latestToPaint = null
    const paint = () => {
      if (document.hidden || !latestToPaint) return
      setMatchData(latestToPaint)
      latestToPaint = null
    }
    document.addEventListener('visibilitychange', paint)

    // "Me" detection. The camera target (Game.Target) follows the local player
    // during their own play and only briefly an opponent during a goal replay,
    // so the most-targeted player across the session is almost certainly "me".
    // A manual override (manualMeRef) always wins when present in the match.
    // It starts with a few votes for whoever you were last time: a match recorded in
    // the background only keeps one camera sample per minute.
    const targetVotes = new Map([[readSaved(ME_LAST), 5]]) // primaryId -> times seen as camera target

    const teamForPrimaryId = (players, pid) => {
      const p = players.find((pp) => pp?.PrimaryId === pid)
      return p?.TeamNum === 0 || p?.TeamNum === 1 ? p.TeamNum : null
    }

    // Resolve who "me" is among the given players: manual override > most-voted
    // camera target > first player. Returns a PrimaryId (or '').
    const resolveMe = (players) => {
      const manual = manualMeRef.current
      if (manual && players.some((p) => p?.PrimaryId === manual)) return manual

      let best = ''
      let bestVotes = -1
      for (const [pid, votes] of targetVotes) {
        if (votes > bestVotes && players.some((p) => p?.PrimaryId === pid)) {
          best = pid
          bestVotes = votes
        }
      }
      if (best) return best

      return players[0]?.PrimaryId || ''
    }

    const updateTrackedPlayer = (stateData) => {
      const players = Array.isArray(stateData?.Players) ? stateData.Players : []
      if (players.length === 0) return

      // Tally a vote for whoever the camera is following this frame.
      const targetName = stateData?.Game?.bHasTarget ? stateData?.Game?.Target?.Name : ''
      if (targetName) {
        const tp = players.find((p) => p?.Name === targetName)
        if (tp?.PrimaryId) targetVotes.set(tp.PrimaryId, (targetVotes.get(tp.PrimaryId) || 0) + 1)
      }

      const me = resolveMe(players)
      if (!me) return
      const mePlayer = players.find((p) => p?.PrimaryId === me)
      trackedPlayerName = mePlayer.Name || trackedPlayerName

      // Capture the main user's lookup keys for MMR polling
      const platform = getPlatformFromPrimaryId(me)
      const identifier = getTrackerIdentifier(mePlayer, platform)
      if (platform && identifier) {
        mainUserPlatform = platform
        mainUserIdentifier = identifier
      }

      if (me !== trackedPlayerPrimaryId) {
        trackedPlayerPrimaryId = me
        setMyPrimaryId(me)
        if (!isBotId(me)) {
          save(ME_LAST, me)
          // So that Rust can read your MMR with the window closed.
          if (!DEMO) rememberMe({ primaryId: me, name: mePlayer.Name || '' }).then(pushPrefs)
        }
      }

      const team = teamForPrimaryId(players, me)
      if (team === 0 || team === 1) trackedTeamNum = team
    }

    // If one side emptied out (everyone quit), the team still there wins, even
    // when it was behind on the scoreboard. Null when both teams are present.
    const teamLeftStanding = (players) => {
      const teams = new Set(players.map((p) => p?.TeamNum).filter((n) => n === 0 || n === 1))
      return teams.size === 1 ? [...teams][0] : null
    }

    // -> { profile } on success, else { status, retryAfter? }. src/ranks.js owns
    // caching/queueing/backoff; a 429 means tracker.gg is rate-limiting us.
    const fetchProfile = async (identifier, platform, primaryId, name, fresh) => {
      if (DEMO) return { profile: demoProfile(identifier) }
      try {
        const { data, cache } = await lookupRanks({ platform, identifier, primaryId, name, fresh })
        if (isMounted) { setTrackerLimitedUntil(0); setPrimeError('') }
        return { profile: data, cached: cache !== 'miss' }
      } catch (err) {
        if (isMounted) {
          // Only Prime answers these: bad token, expired grant or unlinked account.
          setPrimeError([401, 403, 409].includes(err.status) ? err.message : '')
          if (err.status === 429) setTrackerLimitedUntil(Date.now() + (err.retryAfter || 60) * 1000)
        }
        return { status: err.status || 0, retryAfter: err.retryAfter }
      }
    }

    const getPlatformFromPrimaryId = (primaryId) => {
      const platformRaw = (primaryId?.split('|')[0] || '').toLowerCase()
      const PLATFORM_MAP = {
        epic: 'epic',
        steam: 'steam',
        psn: 'psn',
        playstation: 'psn',
        ps4: 'psn',
        ps5: 'psn',
        xbox: 'xbox',
        xboxone: 'xbox',
        xbl: 'xbox',
        switch: 'switch',
        nintendo: 'switch',
      }
      return PLATFORM_MAP[platformRaw] || platformRaw
    }

    // rocket-league.com URL needs SteamID64 for steam, display name otherwise
    const getTrackerIdentifier = (player, platform) => {
      if (platform === 'steam') {
        const idPart = player?.PrimaryId?.split('|')[1]
        if (idPart) return idPart
      }
      return player?.Name || ''
    }

    // Use max player count seen this match so leavers / loading ramps don't
    // misdetect the playlist (a 2v2 momentarily showing 2 players stays 2v2).
    const detectPlaylistId = (count) => {
      if (count === 2) return 10
      if (count === 4) return 11
      if (count === 6) return 13
      return null
    }

    const readMyMmr = (profile, at = Date.now()) => {
      for (const { id } of PLAYLISTS) {
        const seg = profile.segments?.find((s) => s.type === 'playlist' && s.attributes?.playlistId === id)
        readMmr(id, seg?.stats?.rating?.value, at, id === activePlaylistId)
      }
    }

    // MMR updates ~1 min after a match. We can't read it at match end, so we
    // poll the main user's profile and react when the value actually changes.
    // Polling self-limits via pollDeadline so it stops when the app is idle.
    // (With the window closed, watch_mmr in Rust does this.)
    const runMmrPoll = async () => {
      if (Date.now() > pollDeadline) {
        clearInterval(pollTimer)
        pollTimer = null
        return
      }
      if (!mainUserIdentifier || !mainUserPlatform || activePlaylistId == null) return
      const pid = trackedPlayerPrimaryId
      const { profile } = await fetchProfile(mainUserIdentifier, mainUserPlatform, pid, trackedPlayerName, true)
      if (!isMounted || !profile) return
      setTrackerProfiles((prev) => ({ ...prev, [pid]: profile }))
      readMyMmr(profile)
    }

    const bumpMmrPolling = (until) => {
      if (until < Date.now()) return // a match from hours ago, recorded in the background
      pollDeadline = Math.max(pollDeadline, until)
      if (!pollTimer) pollTimer = setInterval(runMmrPoll, DEMO ? 5000 : 45000)
    }

    // Look up every real player of the current match, me first, one at a time and
    // spaced out: tracker.gg lets a single request through and challenges a burst.
    // A PID is "done" on success or a definitive 404; anything else retries later.
    const lookupNext = () => {
      clearTimeout(lookupTimer)
      const players = latestStateData?.Players || []
      // Wait until "me" is known so it goes first.
      const meKnown = !!manualMeRef.current || targetVotes.size > 0 || latestStateAt - firstStateAt > 2000
      if (!isMounted || !meKnown || inflight.size > 0) return
      const pending = players
        .filter((p) => p?.PrimaryId && !isBotId(p.PrimaryId) && !fetchedSet.has(p.PrimaryId))
        .sort((a, b) => (b.PrimaryId === trackedPlayerPrimaryId) - (a.PrimaryId === trackedPlayerPrimaryId))
      if (!pending.length) return
      const time = Date.now()
      const player = time >= gate && pending.find((p) => time >= (nextTry.get(p.PrimaryId) || 0))
      if (!player) {
        const next = Math.max(gate, Math.min(...pending.map((p) => nextTry.get(p.PrimaryId) || 0)))
        lookupTimer = setTimeout(lookupNext, Math.max(100, next - time))
        return
      }
      const pid = player.PrimaryId
      const platform = getPlatformFromPrimaryId(pid)
      const identifier = getTrackerIdentifier(player, platform)
      // Fields not populated yet — a later state will have them.
      if (!platform || !identifier) return

      inflight.add(pid)
      // My own lookup is always fresh: it sets the MMR baseline for the session
      // graph and per-match deltas, so a stale cached value would skew them.
      fetchProfile(identifier, platform, pid, player.Name || '', pid === trackedPlayerPrimaryId).then(({ profile, cached, status, retryAfter }) => {
        inflight.delete(pid)
        if (!isMounted) return
        // Cache hits never touched tracker.gg, so they need no spacing.
        gate = Date.now() + (status === 429 && retryAfter ? (retryAfter + 2) * 1000 : cached ? 0 : TRACKER_SPACING_MS)
        if (profile) {
          fetchedSet.add(pid)
          setTrackerProfiles((prev) => ({ ...prev, [pid]: profile }))
          // Capture the main user's MMR (session start / live value)
          if (pid === trackedPlayerPrimaryId) readMyMmr(profile)
        } else if (status === 404) {
          fetchedSet.add(pid)
          // Never replace a good profile from an earlier match with "not found".
          setTrackerProfiles((prev) => (prev[pid] ? prev : { ...prev, [pid]: null }))
        } else {
          nextTry.set(pid, Date.now() + (retryAfter ? (retryAfter + 2) * 1000 : 20000))
          addDebugInfo(`Ranks ${status || 'offline'}: ${identifier} (${platform}) — retrying later`)
        }
        lookupNext()
      })
    }

    // Push a live-feed entry (capped, newest first). `mine` highlights events
    // involving the local user.
    const pushFeedEvent = (item) => {
      feedSeq += 1
      const entry = { id: `f${feedSeq}`, ...item }
      setEventFeed((prev) => [entry, ...prev].slice(0, 25))
    }

    const newMatch = () => {
      matchStartedAt = 0
      matchSeenAt = 0
      roundStarted = false
      matchOutcomeRecorded = false
      peakBlue = 0
      peakOrange = 0
      hadOpposingTeams = false
      lastKnownWinner = null
      maxPlayerCountThisMatch = 0
    }

    // Winner is a team number or null (unknown). MVP is the top scorer on the
    // winning team (RL's own rule), counted if that's me.
    const recordMatch = (matchKey, winner, result, blueScore, orangeScore, players, at, old) => {
      const signature = `${matchKey}|${winner}|${blueScore}|${orangeScore}`
      if (signature === lastMatchSignature) return
      lastMatchSignature = signature
      matchOutcomeRecorded = true
      if (old) return
      const me = resolveMe(players)
      const mine = players.find((p) => p?.PrimaryId === me)
      const top = players.filter((p) => p?.TeamNum === winner).reduce((a, b) => ((b?.Score || 0) > (a?.Score || 0) ? b : a), null)
      addMatch({
        id: `${at}-${blueScore}-${orangeScore}`,
        startedAt: matchStartedAt || matchSeenAt || at,
        endedAt: at,
        blueScore,
        orangeScore,
        result,
        playlistId: activePlaylistId,
        stats: {
          goals: mine?.Goals || 0, assists: mine?.Assists || 0, saves: mine?.Saves || 0, shots: mine?.Shots || 0,
          score: mine?.Score || 0, demos: mine?.Demos || 0, mvps: top?.PrimaryId && top.PrimaryId === me ? 1 : 0,
        },
      })
      // Watch for the post-match MMR update (~1 min later)
      bumpMmrPolling(at + 6 * 60 * 1000)
      addDebugInfo(`Match ${blueScore}-${orangeScore} → ${result || '?'}`)
    }

    // My team = the team of the resolved "me", falling back to the last one seen.
    const myTeamIn = (players) => teamForPrimaryId(players, resolveMe(players)) ?? trackedTeamNum

    const handleMessage = (message, at, old) => {
      let data = message.Data
      if (typeof data === 'string') {
        try { data = JSON.parse(data) } catch { /* leave as-is when not JSON */ }
      }
      const matchKey = data?.MatchGuid || currentMatchKey || 'no-guid'

      switch (message.Event) {
        case 'Connected':
        case 'Disconnected':
          newMatch()
          inMatch = false
          overlayGoal(false)
          currentMatchKey = ''
          if (!old) {
            setConnected(message.Event === 'Connected')
            addDebugInfo(message.Event === 'Connected' ? '✓ Connected to the game' : 'The game closed the connection')
          }
          break

        case 'MatchCreated':
        case 'MatchInitialized':
          newMatch()
          overlayGoal(false)
          currentMatchKey = data?.MatchGuid || `match-${at}`
          fetchedSet.clear()
          nextTry.clear()
          gate = 0
          setEventFeed([])
          setPlaylistPick(null)
          break

        case 'RoundStarted': // also after each goal, when the countdown ends
          overlayGoal(false)
          roundStarted = true
          matchStartedAt ||= at
          currentMatchKey = matchKey
          // Keep MMR fresh during the match (and capture start MMR if the
          // match-start fetch missed it).
          if (!old) bumpMmrPolling(at + 8 * 60 * 1000)
          break

        // Live feed: goals (rich) + selected statfeed events.
        case 'GoalScored': {
          if (!old) overlayGoal(true)
          const { Scorer: scorer, Assister: assister, GoalSpeed: speed } = data || {}
          if (!scorer?.Name) break
          pushFeedEvent({
            icon: '⚽',
            teamNum: scorer.TeamNum,
            mine: !!trackedPlayerName && scorer.Name === trackedPlayerName,
            key: assister?.Name ? 'feed.goalAssist' : 'feed.goal',
            params: { name: scorer.Name, other: assister?.Name },
            detail: typeof speed === 'number' && speed > 0 ? `${Math.round(speed)} km/h` : '',
          })
          break
        }
        case 'StatfeedEvent': {
          const main = data?.MainTarget
          const cfg = STATFEED_FEED[(data?.EventName || '').toLowerCase()]
          if (!cfg || !main?.Name) break
          pushFeedEvent({
            icon: cfg.icon,
            teamNum: main.TeamNum,
            mine: !!trackedPlayerName && main.Name === trackedPlayerName,
            key: cfg.key,
            params: { name: main.Name, other: data.SecondaryTarget?.Name || '?' },
            detail: '',
          })
          break
        }

        case 'MatchEnded': {
          overlayGoal(false)
          const teams = Array.isArray(data?.Teams) ? data.Teams : latestStateData?.Game?.Teams || []
          const players = Array.isArray(data?.Players) ? data.Players : latestStateData?.Players || []
          const blueScore = Math.max(teams.find((t) => t.TeamNum === 0)?.Score ?? 0, peakBlue)
          const orangeScore = Math.max(teams.find((t) => t.TeamNum === 1)?.Score ?? 0, peakOrange)

          // Winner = the team left standing if the other side quit; otherwise
          // the higher final score (Rocket League never ties). The plugin's
          // WinnerTeamNum only breaks a tie in our captured scores.
          let winner = hadOpposingTeams ? teamLeftStanding(players) : null
          if (winner == null && blueScore !== orangeScore) winner = blueScore > orangeScore ? 0 : 1
          else if (winner == null && (data?.WinnerTeamNum === 0 || data?.WinnerTeamNum === 1)) winner = data.WinnerTeamNum
          if (winner == null) break

          const team = myTeamIn(players)
          recordMatch(matchKey, winner, team == null ? null : winner === team ? 'W' : 'L', blueScore, orangeScore, players, at, old)
          break
        }

        case 'MatchDestroyed': {
          inMatch = false
          overlayGoal(false)
          const hadStarted = roundStarted || peakBlue > 0 || peakOrange > 0
          const players = latestStateData?.Players || []
          const team = myTeamIn(players)
          // Left before the end: the winner is whoever was ahead, and a tie is a loss.
          if (!matchOutcomeRecorded && hadStarted && team != null && hadOpposingTeams) {
            const winner = teamLeftStanding(players) ?? lastKnownWinner
            recordMatch(matchKey, winner, winner === team ? 'W' : 'L', peakBlue, peakOrange, players, at, old)
          }
          newMatch()
          currentMatchKey = ''
          break
        }

        case 'UpdateState': {
          if (!data) break
          latestStateData = data
          inMatch = true
          latestStateAt = at
          firstStateAt ||= at
          matchSeenAt ||= at
          latestToPaint = data
          if (!old) touchSession(at)
          updateTrackedPlayer(data)
          const players = Array.isArray(data.Players) ? data.Players : []
          const teams = Array.isArray(data.Game?.Teams) ? data.Game.Teams : []
          if (players.some((p) => p?.TeamNum === 0) && players.some((p) => p?.TeamNum === 1)) hadOpposingTeams = true
          const blue = teams.find((t) => t.TeamNum === 0)?.Score ?? 0
          const orange = teams.find((t) => t.TeamNum === 1)?.Score ?? 0
          peakBlue = Math.max(peakBlue, blue)
          peakOrange = Math.max(peakOrange, orange)
          if (blue !== orange) lastKnownWinner = blue > orange ? 0 : 1
          else if (data.Game?.bHasWinner && data.Game.Winner) {
            lastKnownWinner = teams.find((t) => t?.Name?.toLowerCase() === data.Game.Winner.toLowerCase())?.TeamNum ?? lastKnownWinner
          }
          currentMatchKey = data.MatchGuid || data.Game?.MatchGuid || currentMatchKey

          // Detect the playlist being played from the peak player count
          // (robust against leavers). Used for the main user's MMR tracking.
          maxPlayerCountThisMatch = Math.max(maxPlayerCountThisMatch, players.length)
          const detected = detectPlaylistId(maxPlayerCountThisMatch)
          if (detected != null) {
            activePlaylistId = detected
            setDetectedPlaylistId(detected)
          }
          break
        }

        // Your MMR, read by Rust while there was no window.
        case 'Mmr':
          if (!old) readMyMmr(data.prime ? skillsProfile(data.prime) : { segments: data.server }, at)
          break
      }
    }

    const handleBatch = (batch) => {
      if (!isMounted) return
      for (const { at, old, msg } of batch) {
        try {
          handleMessage(msg, at, old)
        } catch (err) {
          console.warn('Message ignored:', msg?.Event, err)
        }
      }
      // Once decided, the game shows its own menu, right where the small overlay sits.
      const live = inMatch && !matchOutcomeRecorded
      setPlaying(live)
      feedOverlay({ match: live ? latestStateData : null })
      paint()
      lookupNext()
    }

    let stopDemo = null
    // Deferred so that React's double mount in development only attaches once.
    const start = setTimeout(() => {
      startOverlay().catch((err) => console.warn('overlay:', err))
      if (DEMO) {
        stopDemo = startDemo((msg) => handleBatch([{ at: Date.now(), old: false, msg }]))
        return
      }
      const onMessages = new Channel()
      let confirmed = false
      onMessages.onmessage = (batch) => {
        handleBatch(batch)
        if (confirmed) return
        confirmed = true
        // Hasta que esto no llega, Rust conserva lo grabado en la bandeja.
        saved().then((ok) => ok && invoke('confirm'))
      }
      // Con el historial leído, para no contar dos veces una partida.
      loaded.then(() => isMounted && invoke('attach', { onMessages }).then((online) => isMounted && setConnected(online)))
    })

    return () => {
      isMounted = false
      clearTimeout(start)
      stopDemo?.()
      document.removeEventListener('visibilitychange', paint)
      clearInterval(pollTimer)
      clearTimeout(lookupTimer)
    }
  }, [])

  const selectedPlaylistId = playlistPick ?? detectedPlaylistId ?? 11
  useEffect(() => {
    feedOverlay({ profiles: trackerProfiles, me: myPrimaryId, playlistId: selectedPlaylistId, feed: eventFeed })
  }, [trackerProfiles, myPrimaryId, selectedPlaylistId, eventFeed, lang])
  const limited = trackerLimitedUntil > now
  const limitedMins = Math.max(1, Math.ceil((trackerLimitedUntil - now) / 60000))

  const players = matchData?.Players || []
  const myTeam = players.find((p) => p?.PrimaryId === myPrimaryId)?.TeamNum
  // Boost is a spectator-only field: only your own team has it (see CLAUDE.md).
  const boostTeam = myTeam === 0 || myTeam === 1 ? myTeam : players.find((p) => typeof p?.Boost === 'number')?.TeamNum

  const renderTeam = (teamNum) => (
    <div className={`team ${teamNum === 0 ? 'blue' : 'orange'}`}>
      {players
        .filter((p) => p?.TeamNum === teamNum)
        .map((p) => (
          <PlayerCard
            key={p.PrimaryId || p.Name}
            player={p}
            profile={trackerProfiles[p.PrimaryId]}
            playlistId={selectedPlaylistId}
            isMe={!!p.PrimaryId && p.PrimaryId === myPrimaryId}
            onSelectMe={handleSelectMe}
            onProfile={openProfile}
            showBoost={settings.showBoost && boostTeam != null && p.TeamNum === boostTeam}
            showCareer={settings.showCareer}
            limited={limited}
            lang={lang}
            isBot={isBotId(p.PrimaryId)}
          />
        ))}
    </div>
  )

  const setupLink = <a href={t('setup.url')} target="_blank" rel="noreferrer">{t('setup.link')}</a>
  const connLabel = t(connected ? (matchData ? 'conn.live' : 'conn.connected') : 'conn.connecting')

  if (welcomeStep) {
    return (
      <div className="app">
        <header className="topbar welcome-top">
          <h1 className="brand"><img src="/logo.svg" alt="" width="26" height="26" />RL Match <b>Pulse</b></h1>
          {welcomeStep !== 'lang' && <button type="button" className="btn" onClick={() => { setView('match'); closeWelcome() }}>{t('wel.skip')}</button>}
        </header>
        <Welcome step={welcomeStep} lang={lang} connected={connected} port={settings.statsPort} />
      </div>
    )
  }

  return (
    <div className="app" style={{ '--boost': BOOST_MOTION[settings.refresh] }}>
      {DEMO && <DemoPanel />}
      <header className="topbar">
        <h1 className="brand"><img src="/logo.svg" alt="" width="26" height="26" />RL Match <b>Pulse</b></h1>
        <div className="tabs-slot">
        {matchData && view === 'match' && (
          <div className="tabs" role="group" aria-label={t('tabs.label')}>
            {PLAYLISTS.map((p) => (
              <button
                key={p.id}
                type="button"
                aria-pressed={selectedPlaylistId === p.id}
                className={selectedPlaylistId === p.id ? 'tab active' : 'tab'}
                onClick={() => setPlaylistPick(p.id === detectedPlaylistId ? null : p.id)}
                title={p.id === detectedPlaylistId ? t('tabs.detected') : ''}
              >
                {p.label}
              </button>
            ))}
          </div>
        )}
        </div>
        <div className="topbar-right">
          <nav className="tabs" aria-label={t('nav.label')}>
            {['match', 'profile', 'history', 'settings'].map((v) => (
              <button key={v} type="button" className={v === view ? 'tab active' : 'tab'} aria-current={v === view ? 'page' : undefined} onClick={() => show(v)}>{t(`nav.${v}`)}</button>
            ))}
          </nav>
          <div className={`conn ${connected ? 'connected' : 'connecting'}`}><i />{connLabel}</div>
        </div>
      </header>

      {update && <UpdateNotice key={update} version={update} playing={playing} />}
      {primeError && <div className="notice warn" role="status">{t('notice.prime', { msg: primeError })}</div>}
      {limited && (
        <div className="notice warn" role="status">
          {t('notice.limited', { mins: limitedMins })}
        </div>
      )}

      {view === 'match' && matchData && !connected && <div className="notice info" role="status">{t('notice.offline')} {setupLink}</div>}

      {view === 'settings' ? (
        <Settings initialSection={settingsSection} settings={settings} myPrimaryId={myPrimaryId} log={debugInfo} connLabel={connLabel} onReset={() => { resetSession(); setEventFeed([]) }} onForgetMe={forgetMe} onClose={() => setView('match')} />
      ) : view === 'profile' ? (
        <Profile viewed={viewed} onView={setViewed} onChangePlayer={changePlayer} onOpenHistory={openHistory} />
      ) : view === 'history' ? (
        <History />
      ) : matchData ? (
        <main className={settings.showSession ? 'layout' : 'layout solo'}>
          <section className="live">
            <Scoreboard game={matchData.Game} playlistLabel={PLAYLISTS.find((p) => p.id === detectedPlaylistId)?.label} lang={lang} />
            <div className="teams">
              {renderTeam(0)}
              {renderTeam(1)}
            </div>
            {settings.showFeed && eventFeed.length > 0 && <Feed eventFeed={eventFeed} lang={lang} />}
          </section>
          {settings.showSession && (
            <Session now={now} lang={lang} onOpenHistory={openHistory} />
          )}
        </main>
      ) : (
        <main className="waiting">
          <div className="waiting-title">{t(connected ? 'wait.connected' : 'wait.connecting')}</div>
          <p className="muted">{t('wait.help')}</p>
          {!connected && <p className="setup">{setupLink}</p>}
          {!DEMO && <a className="btn demo-link" href="?demo">{t('wait.demo')}</a>}
          <details className="debug">
            <summary>{t('wait.log')}</summary>
            {debugInfo.map((info, idx) => (
              <div key={idx}>{info}</div>
            ))}
          </details>
        </main>
      )}
    </div>
  )
}

export default App
