// Modo demo (?demo): la partida inventada la lleva Rust (core/src/demo.rs); los botones están
// en live.js. Aquí queda saber si está puesto, y los jugadores de ejemplo de la guía y del overlay.
export const DEMO = typeof location !== 'undefined' && new URLSearchParams(location.search).has('demo')

// Un perfil como los de verdad, con sus rangos solo en 2v2.
export const exampleProfile = ([tier, rank, division, mmr], [wins, goals, accuracy]) => ({
  segments: [
    { type: 'playlist', attributes: { playlistId: 11 }, stats: { tier: { value: tier, metadata: { name: rank } }, division: { metadata: { name: `Division ${division}` } }, rating: { value: mmr } } },
    { type: 'overview', stats: { wins: { displayValue: String(wins) }, goals: { displayValue: String(goals) }, goalShotRatio: { displayValue: String(accuracy) } } },
  ],
})
export const EXAMPLE_PROFILE = exampleProfile([14, 'Diamond II', 'I', 1015], [3048, 3348, 28])
