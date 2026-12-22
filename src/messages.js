// Separa el flujo del juego en mensajes JSON: por líneas, por \0 o contando llaves.
export function extractMessages(buffer) {
  const messages = []

  if (buffer.includes('\n')) {
    const lines = buffer.split(/\r?\n/)
    const remaining = lines.pop()
    for (const line of lines) {
      const trimmed = line.trim()
      if (trimmed) messages.push(trimmed)
    }
    return { messages, remaining }
  }

  if (buffer.includes('\0')) {
    const parts = buffer.split('\0')
    const remaining = parts.pop()
    for (const part of parts) {
      const trimmed = part.trim()
      if (trimmed) messages.push(trimmed)
    }
    return { messages, remaining }
  }

  let depth = 0
  let start = -1
  let remaining = buffer
  for (let i = 0; i < buffer.length; i++) {
    if (buffer[i] === '{') {
      if (depth === 0) start = i
      depth++
    } else if (buffer[i] === '}') {
      depth--
      if (depth === 0 && start !== -1) {
        messages.push(buffer.slice(start, i + 1))
        remaining = buffer.slice(i + 1)
        start = -1
      }
    }
  }

  return { messages, remaining }
}

// Los únicos eventos que usa la app. El juego manda bastantes más (cada toque de
// bola, cada segundo del reloj…).
const USED = new Set(['UpdateState', 'GoalScored', 'StatfeedEvent', 'MatchCreated', 'MatchInitialized', 'RoundStarted', 'MatchEnded', 'MatchDestroyed'])
const EVENT = /^\s*\{\s*"Event"\s*:\s*"(\w+)"/

// Quita lo que no se usa y, de varios UpdateState seguidos, deja solo el último (cada
// uno trae el estado completo). Se hace antes de JSON.parse, que es lo caro. Un mensaje
// que no se reconozca pasa tal cual.
export function relevantMessages(messages) {
  const out = []
  let lastWasState = false
  for (const m of messages) {
    const event = EVENT.exec(m)?.[1]
    if (event && !USED.has(event)) continue
    const isState = event === 'UpdateState'
    if (isState && lastWasState) out[out.length - 1] = m
    else out.push(m)
    lastWasState = isState
  }
  return out
}
