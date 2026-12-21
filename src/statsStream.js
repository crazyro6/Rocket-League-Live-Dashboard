// La Stats API del juego como ReadableStream, igual que antes llegaba por /rl:
// el socket TCP lo abre Rust (stats_connect) y manda los trozos por un canal.
import { Channel, invoke } from '@tauri-apps/api/core'

export function openStatsStream(signal) {
  const enc = new TextEncoder()
  let id = null
  return new ReadableStream({
    async start(c) {
      const channel = new Channel()
      channel.onmessage = (ev) => {
        if (ev.kind === 'chunk') c.enqueue(enc.encode(ev.text))
        else c.close()
      }
      try {
        id = await invoke('stats_connect', { onEvent: channel })
      } catch (err) {
        // Juego cerrado o fuera de partida: se cierra limpio y App reconecta, como hacía /rl.
        console.warn('Stats API:', err)
        c.close()
        return
      }
      const abort = () => {
        invoke('stats_disconnect', { id })
        c.error(new DOMException('aborted', 'AbortError'))
      }
      // Pudo cancelarse mientras se abría (React lo hace al montar en desarrollo).
      if (signal?.aborted) abort()
      else signal?.addEventListener('abort', abort)
    },
    cancel() {
      if (id != null) invoke('stats_disconnect', { id })
    },
  })
}
