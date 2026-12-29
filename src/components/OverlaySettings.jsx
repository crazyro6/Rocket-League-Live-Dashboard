import { useEffect, useMemo, useRef, useState } from 'react'
import { invoke } from '@tauri-apps/api/core'
import { t } from '../i18n'
import { setSetting } from '../settings'
import { EXAMPLE_PROFILE, exampleProfile } from '../demo'
import { resetLayer } from '../overlay'
import { DEFAULT_OVERLAY, FIELDS, LAYERS, WHEN, WHO, buildModel, isShown, newItem } from '../overlayModel'
import { drawElement } from '../overlayDraw'
import { Choice, Row, Switch } from './SettingRows'

// Una partida inventada, para colocar los elementos sin tener el juego abierto.
const player = (Name, TeamNum, Score, Goals, Assists, Saves, Shots, Boost) => ({ Name, PrimaryId: `Epic|${Name}|0`, TeamNum, Score, Goals, Assists, Saves, Shots, Boost })
const PLAYERS = [player('RocketFan', 0, 342, 2, 0, 1, 4, 64), player('Kairo', 0, 215, 0, 2, 2, 1, 33), player('Zephyr', 1, 268, 1, 0, 3, 3), player('Mako', 1, 154, 0, 1, 1, 2)]
const PROFILES = {
  RocketFan: EXAMPLE_PROFILE,
  Kairo: exampleProfile([9, 'Gold III', 'II', 661], [1609, 7909, 29]),
  Zephyr: exampleProfile([19, 'Grand Champion I', 'IV', 1439], [1987, 2287, 27]),
  Mako: exampleProfile([21, 'Grand Champion III', 'IV', 1611], [2399, 8699, 39]),
}
const SAMPLE = {
  match: { Players: PLAYERS, Game: { Teams: [{ TeamNum: 0, Score: 2 }, { TeamNum: 1, Score: 1 }], TimeSeconds: 143 } },
  profiles: Object.fromEntries(PLAYERS.map((p) => [p.PrimaryId, PROFILES[p.Name]])),
  me: 'Epic|RocketFan|0',
  playlistId: 11,
  session: { history: ['W', 'W', 'L', 'W'].map((result) => ({ result })), mmrSession: { 11: { start: 997, current: 1015 } }, mmrActivePlaylist: 11, mmrSeries: { 11: [997, 1006, 997, 1006, 1015] } },
  feed: [
    { icon: '⚽', teamNum: 0, key: 'feed.goalAssist', params: { name: 'RocketFan', other: 'Kairo' }, detail: '104 km/h' },
    { icon: '🧤', teamNum: 1, key: 'feed.save', params: { name: 'Zephyr' } },
    { icon: '💥', teamNum: 0, key: 'feed.demolish', params: { name: 'Kairo', other: 'Mako' } },
  ],
}

const clamp = (v, min, max) => Math.min(max, Math.max(min, v))
// Se pega a los bordes y al centro al pasar cerca. `room`: lo que puede recorrer, en píxeles.
const snap = (v, room) => [0, 0.5, 1].find((edge) => Math.abs(v - edge) * room < 8) ?? clamp(v, 0, 1)
const MIN_SIZE = 0.5
const MAX_SIZE = 3

function Element({ item, stageH, dim, selected, onSelect, onChange, onRemove }) {
  const [draft, setDraft] = useState(null) // mientras se arrastra
  const canvas = useRef(null)
  const box = useRef(null)
  const shown = { ...item, ...draft }
  const model = buildModel(item, SAMPLE)
  const key = JSON.stringify([model, shown.size, shown.bg, stageH])
  useEffect(() => {
    const [model, size, bg, stageH] = JSON.parse(key)
    if (!stageH) return
    const dpr = window.devicePixelRatio
    drawElement(canvas.current, model, { bg, k: size * stageH / 1080 * dpr }).then(() => {
      if (canvas.current) canvas.current.style.width = `${canvas.current.width / dpr}px`
    })
  }, [key])

  // mode: 'move' o 'size'. La esquina de cambiar el tamaño mira hacia el centro de la pantalla.
  const drag = (mode) => (e) => {
    if (e.button !== 0) return
    e.preventDefault()
    e.stopPropagation()
    onSelect()
    box.current.focus()
    const el = e.currentTarget
    el.setPointerCapture(e.pointerId)
    const stage = box.current.parentElement.getBoundingClientRect()
    const rect = box.current.getBoundingClientRect()
    let next = null
    const move = (ev) => {
      const dx = ev.clientX - e.clientX
      const dy = ev.clientY - e.clientY
      if (mode === 'move') {
        const roomX = stage.width - rect.width
        const roomY = stage.height - rect.height
        next = { x: roomX > 0 ? snap(item.x + dx / roomX, roomX) : 0, y: roomY > 0 ? snap(item.y + dy / roomY, roomY) : 0 }
      } else {
        const grow = item.x <= 0.5 ? dx / (1 - item.x) : -dx / item.x
        next = { size: clamp(Math.round(item.size * (1 + grow / rect.width) * 20) / 20, MIN_SIZE, MAX_SIZE) }
      }
      setDraft(next)
    }
    const end = () => {
      el.removeEventListener('pointermove', move)
      el.removeEventListener('pointerup', end)
      el.removeEventListener('pointercancel', end)
      if (next) onChange(next)
      setDraft(null)
    }
    el.addEventListener('pointermove', move)
    el.addEventListener('pointerup', end)
    el.addEventListener('pointercancel', end)
  }

  const onKeyDown = (e) => {
    const step = { ArrowLeft: ['x', -0.01], ArrowRight: ['x', 0.01], ArrowUp: ['y', -0.01], ArrowDown: ['y', 0.01] }[e.key]
    if (step) onChange({ [step[0]]: clamp(item[step[0]] + step[1], 0, 1) })
    else if (e.key === 'Delete') onRemove()
    else return
    e.preventDefault()
  }

  const style = { left: `${shown.x * 100}%`, top: `${shown.y * 100}%`, transform: `translate(${-shown.x * 100}%, ${-shown.y * 100}%)` }
  if (dim) return <div className="hud-item dim" style={style} aria-hidden="true"><canvas ref={canvas} /></div>
  return (
    <div ref={box} className={selected ? 'hud-item selected' : 'hud-item'} style={style} role="button" tabIndex={0} aria-pressed={selected} aria-label={t(`ov.type.${item.type}`)}
      onPointerDown={drag('move')} onFocus={onSelect} onKeyDown={onKeyDown}>
      <canvas ref={canvas} />
      {selected && <i className={`hud-grip ${item.x <= 0.5 ? 'right' : 'left'} ${item.y <= 0.5 ? 'bottom' : 'top'}`} onPointerDown={drag('size')} />}
    </div>
  )
}

const MODIFIERS = [['ctrlKey', 2, 'Ctrl'], ['altKey', 1, 'Alt'], ['shiftKey', 4, 'Shift']]
function KeyPicker({ label, help, value, taken, onChange }) {
  const [listening, setListening] = useState(false)
  const [error, setError] = useState('')
  const onKeyDown = async (e) => {
    if (!listening) return
    e.preventDefault()
    e.stopPropagation() // Esc cierra los ajustes
    if (e.key === 'Escape') return setListening(false)
    if (['Control', 'Alt', 'Shift', 'Meta', 'AltGraph'].includes(e.key) || e.repeat) return
    const mods = MODIFIERS.filter(([prop]) => e[prop])
    const vk = e.keyCode
    // Una tecla suelta dejaría de funcionar en el juego; las F1-F24 no molestan.
    if (!mods.length && !(vk >= 112 && vk <= 135)) return setError(t('ov.key.needMod'))
    const name = /^(Key|Digit)/.test(e.code) ? e.code.replace(/^(Key|Digit)/, '') : e.key.length === 1 ? e.key.toUpperCase() : e.key
    const key = { modifiers: mods.reduce((sum, m) => sum + m[1], 0), vk, label: [...mods.map((m) => m[2]), name].join(' + ') }
    setListening(false)
    if (taken.modifiers === key.modifiers && taken.vk === key.vk) return setError(t('ov.key.same'))
    if (!await invoke('overlay_key_free', { key }).catch(() => true)) return setError(t('ov.key.taken', { key: key.label }))
    setError('')
    onChange(key)
  }
  return (
    <Row label={label} help={error ? <span className="neg" role="status">{error}</span> : help}>
      <button type="button" className="btn key" onClick={() => { setListening(true); setError('') }} onBlur={() => setListening(false)} onKeyDown={onKeyDown}>{listening ? t('ov.key.press') : value.label}</button>
    </Row>
  )
}

function Range({ label, value, min, max, step, onChange }) {
  return (
    <label className="hud-range"><span>{label}</span>
      <input type="range" min={min} max={max} step={step} value={value} onChange={(e) => onChange(Number(e.target.value))} />
      <output>{Math.round(value * 100)} %</output>
    </label>
  )
}

export default function OverlaySettings({ overlay }) {
  const [layer, setLayer] = useState('small')
  const [selectedId, setSelected] = useState(null)
  const [sim, setSim] = useState(null) // null | 'play' | 'goal'
  const [stageH, setStageH] = useState(0)
  const stage = useRef(null)
  useEffect(() => {
    const watch = new ResizeObserver(([entry]) => setStageH(entry.contentRect.height))
    watch.observe(stage.current)
    return () => watch.disconnect()
  }, [])
  useEffect(() => {
    if (!sim) return
    const timer = setTimeout(() => setSim((s) => (s === 'play' ? 'goal' : null)), sim === 'play' ? 1200 : 3500)
    return () => clearTimeout(timer)
  }, [sim])

  const { items, when, key } = overlay[layer]
  const other = LAYERS.find((l) => l !== layer)
  const selected = items.find((i) => i.id === selectedId)
  const set = (patch) => setSetting('overlay', { ...overlay, ...patch })
  const setLayerTo = (patch) => set({ [layer]: { ...overlay[layer], ...patch } })
  const change = (id) => (patch) => setLayerTo({ items: items.map((i) => (i.id === id ? { ...i, ...patch } : i)) })
  const remove = (id) => setLayerTo({ items: items.filter((i) => i.id !== id) })
  const add = (type) => {
    const item = { ...newItem(type), size: layer === 'full' ? 1.3 : 1 }
    setLayerTo({ items: [...items, item] })
    setSelected(item.id)
  }

  const visible = useMemo(() => {
    if (sim) return LAYERS.filter((l) => isShown(overlay[l].when, { flipped: false, goal: sim === 'goal' })).flatMap((l) => overlay[l].items.map((item) => ({ item, dim: true })))
    // Lo fijo del otro overlay se ve apagado, para no poner nada encima.
    return [...(overlay[other].when === 'always' ? overlay[other].items.map((item) => ({ item, dim: true })) : []), ...items.map((item) => ({ item, dim: false }))]
  }, [overlay, other, items, sim])

  return <>
    <Switch label={t('ov.on')} help={t('ov.on.help')} checked={overlay.on} onChange={(on) => set({ on })} />

    <div className="hud">
      <div className="hud-bar">
        <div className="tabs" role="group" aria-label={t('ov.which')}>
          {LAYERS.map((l) => <button key={l} type="button" className={l === layer ? 'tab active' : 'tab'} aria-pressed={l === layer} onClick={() => { setLayer(l); setSelected(null); setSim(null) }}>{t(`ov.${l}`)}</button>)}
        </div>
        <button type="button" className="btn" disabled={!!sim} onClick={() => { setSelected(null); setSim('play') }}>{t(sim ? `ov.sim.${sim}` : 'ov.sim')}</button>
      </div>
      <div ref={stage} className={sim ? 'hud-stage sim' : 'hud-stage'} onPointerDown={(e) => e.target === e.currentTarget && setSelected(null)}>
        {visible.map(({ item, dim }) => (
          <Element key={`${item.id}${dim}`} item={item} dim={dim} stageH={stageH} selected={item.id === selectedId}
            onSelect={() => setSelected(item.id)} onChange={change(item.id)} onRemove={() => remove(item.id)} />
        ))}
      </div>
      <div className="hud-panel">
        {selected ? <>
          <div className="hud-bar">
            <b>{t(`ov.type.${selected.type}`)}</b>
            <button type="button" className="btn" onClick={() => remove(selected.id)}>{t('ov.remove')}</button>
          </div>
          {selected.type === 'players' && (
            <div className="tabs" role="group" aria-label={t('ov.who')}>
              {WHO.map((w) => <button key={w} type="button" className={w === selected.who ? 'tab active' : 'tab'} aria-pressed={w === selected.who} onClick={() => change(selected.id)({ who: w })}>{t(`ov.who.${w}`)}</button>)}
            </div>
          )}
          {FIELDS[selected.type].length > 0 && (
            <div className="hud-fields">
              {FIELDS[selected.type].map((f) => (
                <label key={f}><input type="checkbox" checked={selected.fields.includes(f)}
                  onChange={(e) => change(selected.id)({ fields: FIELDS[selected.type].filter((x) => (x === f ? e.target.checked : selected.fields.includes(x))) })} />{t(`ov.field.${f}`)}</label>
              ))}
            </div>
          )}
          <div className="hud-ranges">
            <Range label={t('ov.size')} min={MIN_SIZE} max={MAX_SIZE} step={0.05} value={selected.size} onChange={(size) => change(selected.id)({ size })} />
            <Range label={t('ov.bg')} min={0} max={1} step={0.05} value={selected.bg} onChange={(bg) => change(selected.id)({ bg })} />
          </div>
        </> : <p>{t(items.length ? 'ov.hint' : 'ov.empty')}</p>}
        <div className="hud-add">
          <span>{t('ov.add')}</span>
          {Object.keys(FIELDS).map((type) => <button key={type} type="button" className="btn" onClick={() => add(type)}>{t(`ov.type.${type}`)}</button>)}
        </div>
      </div>
    </div>

    <Choice label={t('ov.when')} help={t(`ov.when.${when}.help`, { key: key.label })} value={when} onChange={(v) => { if (v === 'always' && when !== v && !window.confirm(t('ov.when.always.confirm'))) return; resetLayer(layer); setLayerTo({ when: v }) }} options={WHEN.map((w) => [w, t(`ov.when.${w}`)])} />
    <KeyPicker key={layer} label={t('ov.key')} help={t(`ov.key.${layer}`)} value={key} taken={overlay[other].key} onChange={(k) => setLayerTo({ key: k })} />
    <Switch label={t('ov.menus')} help={t('ov.menus.help')} checked={overlay.menus} onChange={(menus) => set({ menus })} />
    <Row label={t('ov.reset')} help={t(`ov.reset.${layer}`)}>
      <button type="button" className="btn" onClick={() => { if (window.confirm(t('ov.reset.confirm'))) { setLayerTo({ items: DEFAULT_OVERLAY[layer].items }); setSelected(null) } }}>{t('ov.reset.do')}</button>
    </Row>
    <p className="set-note">{t('ov.note')}</p>
  </>
}
