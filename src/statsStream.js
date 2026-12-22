// La Stats API del juego como ReadableStream: el socket TCP lo abre Rust
// (stats_connect) y manda los trozos por un canal.
import { Channel, invoke } from '@tauri-apps/api/core'

// -> el stream ya conectado, o null si el juego no responde (cerrado).
export async function openStatsStream(port, signal) {
  const enc = new TextEncoder()
  let id = null
  let controller
  let closed = false
  const stream = new ReadableStream({
    start(c) { controller = c },
    cancel() {
      closed = true
      invoke('stats_disconnect', { id })
    },
  })

  const channel = new Channel()
  channel.onmessage = (ev) => {
    if (closed) return
    if (ev.kind === 'chunk') return controller.enqueue(enc.encode(ev.text))
    closed = true
    controller.close()
  }

  try {
    id = await invoke('stats_connect', { port, onEvent: channel })
  } catch {
    return null
  }
  // Pudo cancelarse mientras se abría (React lo hace al montar en desarrollo).
  if (signal.aborted) {
    invoke('stats_disconnect', { id })
    return null
  }
  signal.addEventListener('abort', () => {
    if (closed) return
    closed = true
    invoke('stats_disconnect', { id })
    controller.error(new DOMException('aborted', 'AbortError'))
  })
  return stream
}
