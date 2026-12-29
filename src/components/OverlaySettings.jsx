import { useEffect, useMemo, useRef, useState } from 'react'
import { invoke } from '@tauri-apps/api/core'
import { t } from '../i18n'
import { setSetting } from '../settings'
import { DEFAULT_OVERLAY, FIELDS, LAYERS, WHEN, WHO, newItem } from '../overlayModel'
import { Choice, Row, Switch } from './SettingRows'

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
  const { type, who, fields } = item
  const key = JSON.stringify([{ type, who, fields, size: shown.size, bg: shown.bg }, stageH])
  const turn = useRef({ asked: 0, drawn: 0 })
  // Lo pinta Rust, con una partida inventada: así se ve tal como sale en el juego.
  useEffect(() => {
    const [item, stageH] = JSON.parse(key)
    if (!stageH) return
    const dpr = window.devicePixelRatio
    const n = ++turn.current.asked
    invoke('overlay_sample', { item: { id: '', x: 0, y: 0, ...item }, k: item.size * stageH / 1080 * dpr }).then((data) => {
      if (!canvas.current || n < turn.current.drawn) return // ya hay uno más nuevo
      turn.current.drawn = n
      const width = new DataView(data).getUint32(0, true)
      const image = new ImageData(new Uint8ClampedArray(data, 4), width)
      Object.assign(canvas.current, { width, height: image.height })
      canvas.current.style.width = `${width / dpr}px`
      canvas.current.getContext('2d').putImageData(image, 0, 0)
    }).catch((err) => console.warn('overlay:', err))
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
      <i className={`hud-grip ${item.x <= 0.5 ? 'right' : 'left'} ${item.y <= 0.5 ? 'bottom' : 'top'}`} onPointerDown={drag('size')} />
    </div>
  )
}

const MODIFIERS = [['ctrlKey', 2, 'Ctrl'], ['altKey', 1, 'Alt'], ['shiftKey', 4, 'Shift']]
function KeyPicker({ label, value, taken, onChange }) {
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
    <>
      <button type="button" className="btn key" title={label} aria-label={`${label}: ${value.label}`} onClick={() => { setListening(true); setError('') }} onBlur={() => setListening(false)} onKeyDown={onKeyDown}>{listening ? t('ov.key.press') : <>{value.label} <span aria-hidden="true">✎</span></>}</button>
      {error && <p className="neg" role="status">{error}</p>}
    </>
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
    if (sim) return LAYERS.filter((l) => overlay[l].when === 'always' || (overlay[l].when === 'goal' && sim === 'goal')).flatMap((l) => overlay[l].items.map((item) => ({ item, dim: true })))
    // Lo fijo del otro overlay se ve apagado, para no poner nada encima.
    return [...(overlay[other].when === 'always' ? overlay[other].items.map((item) => ({ item, dim: true })) : []), ...items.map((item) => ({ item, dim: false }))]
  }, [overlay, other, items, sim])

  return <>
    <Switch label={t('ov.on')} help={`${t('ov.on.help')} ${t('ov.on.keys', { small: overlay.small.key.label, full: overlay.full.key.label })}`} checked={overlay.on} onChange={(on) => set({ on })} />

    <div className="hud">
      <div className="ov-cards" role="group" aria-label={t('ov.which')}>
        {LAYERS.map((l) => (
          <div key={l} className={l === layer ? 'ov-card active' : 'ov-card'}>
            <div className="ov-card-head">
              <b>{t(`ov.${l}`)}</b>
              <KeyPicker label={t('ov.key')} value={overlay[l].key} taken={overlay[LAYERS.find((o) => o !== l)].key} onChange={(k) => set({ [l]: { ...overlay[l], key: k } })} />
            </div>
            <p>{[...new Set(overlay[l].items.map((i) => t(`ov.type.${i.type}`)))].join(', ') || t('ov.nothing')} · {t(`ov.when.${overlay[l].when}`)}</p>
            <button type="button" className="ov-edit" aria-pressed={l === layer} aria-label={t(`ov.edit.${l}`)} onClick={() => { setLayer(l); setSelected(null); setSim(null) }}>{t(l === layer ? 'ov.editing' : 'ov.edit')}</button>
          </div>
        ))}
      </div>
      <div className="hud-bar">
        <div><div className="set-label">{t(`ov.edit.${layer}`)}</div><p>{t(items.length ? 'ov.hint' : 'ov.empty')}</p></div>
        <button type="button" className="btn" disabled={!!sim} onClick={() => { setSelected(null); setSim('play') }}>{t(sim ? `ov.sim.${sim}` : 'ov.sim')}</button>
      </div>
      <div ref={stage} className={sim ? 'hud-stage sim' : 'hud-stage'} onPointerDown={(e) => e.target === e.currentTarget && setSelected(null)}>
        {visible.map(({ item, dim }) => (
          <Element key={`${item.id}${dim}`} item={item} dim={dim} stageH={stageH} selected={item.id === selectedId}
            onSelect={() => setSelected(item.id)} onChange={change(item.id)} onRemove={() => remove(item.id)} />
        ))}
      </div>
      <div className="hud-panel">
        {selected && <>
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
        </>}
        <div className="hud-add">
          <span>{t('ov.add')}</span>
          {Object.keys(FIELDS).map((type) => <button key={type} type="button" className="btn" onClick={() => add(type)}>{t(`ov.type.${type}`)}</button>)}
        </div>
      </div>
    </div>

    <Choice label={t('ov.when')} help={t(`ov.when.${when}.help`, { key: key.label })} value={when} onChange={(v) => { if (v === 'always' && when !== v && !window.confirm(t('ov.when.always.confirm'))) return; setLayerTo({ when: v }) }} options={WHEN.map((w) => [w, t(`ov.when.${w}`)])} />
    <Switch label={t('ov.menus')} help={t('ov.menus.help')} checked={overlay.inMenus} onChange={(inMenus) => set({ inMenus })} />
    <Row label={t('ov.reset')} help={t(`ov.reset.${layer}`)}>
      <button type="button" className="btn" onClick={() => { if (window.confirm(t('ov.reset.confirm'))) { setLayerTo({ items: DEFAULT_OVERLAY[layer].items }); setSelected(null) } }}>{t('ov.reset.do')}</button>
    </Row>
    <p className="set-note">{t('ov.note')}</p>
  </>
}
