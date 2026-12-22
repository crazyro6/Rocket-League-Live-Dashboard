export const PLAYLISTS = [
  { id: 10, label: '1v1' },
  { id: 11, label: '2v2' },
  { id: 13, label: '3v3' },
]

// A match's MMR change is "pending" for a while after it ends; after that we
// give up (casual game, or tracker.gg never showed a change) and show "—".
const MMR_PENDING_MS = 10 * 60 * 1000
export const isMmrPending = (m, now = Date.now()) => m.mmrDelta == null && m.playlistId != null && now - (m.endedAt || 0) < MMR_PENDING_MS
