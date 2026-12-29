// Modo demo (?demo): la partida inventada la lleva Rust (core/src/demo.rs); los botones están
// en live.js. Aquí queda saber si está puesto, y el jugador de ejemplo de la guía.
export const DEMO = typeof location !== 'undefined' && new URLSearchParams(location.search).has('demo')

// Un perfil como los de verdad, con sus rangos solo en 2v2.
export const EXAMPLE_PROFILE = {
  segments: [
    { type: 'playlist', attributes: { playlistId: 11 }, stats: { tier: { value: 14, metadata: { name: 'Diamond II' } }, division: { metadata: { name: 'Division I' } }, rating: { value: 1015 } } },
    { type: 'overview', stats: { wins: { displayValue: '3048' }, goals: { displayValue: '3348' }, goalShotRatio: { displayValue: '28' } } },
  ],
}
