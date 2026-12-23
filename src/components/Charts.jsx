import { useEffect, useRef, useState } from 'react'
import { ticks } from '../history'

const PAD = { top: 12, right: 12, bottom: 24, left: 44 }

// Marco común: mide el ancho, y con el ratón o las flechas elige una posición del eje X
// y enseña su detalle. `children` dibuja; `tip` es el contenido del detalle.
function Plot({ height, count, label, right = PAD.right, tip, onPick, children }) {
  const ref = useRef(null)
  const [width, setWidth] = useState(0)
  const [hover, setHover] = useState(null)
  useEffect(() => {
    const ro = new ResizeObserver(([e]) => setWidth(Math.floor(e.contentRect.width)))
    ro.observe(ref.current)
    return () => ro.disconnect()
  }, [])
  const band = Math.max(0, width - PAD.left - right) / count
  const x = (i) => PAD.left + band * (i + 0.5)
  const clamp = (i) => Math.max(0, Math.min(count - 1, i))
  const at = hover == null ? null : clamp(hover)
  const onKeyDown = (e) => {
    if (e.key === 'ArrowLeft' || e.key === 'ArrowRight') {
      e.preventDefault()
      setHover(clamp((at ?? count) + (e.key === 'ArrowLeft' ? -1 : 1)))
    } else if (e.key === 'Enter' && at != null) onPick?.(at)
  }
  return (
    <div className="plot" ref={ref} style={{ height }}>
      {width > 0 && (
        <svg width={width} height={height} role="img" aria-label={label} tabIndex={0} className={onPick ? 'pick' : ''}
          onPointerMove={(e) => setHover(clamp(Math.floor((e.clientX - e.currentTarget.getBoundingClientRect().left - PAD.left) / band)))}
          onPointerLeave={() => setHover(null)} onBlur={() => setHover(null)} onKeyDown={onKeyDown} onClick={() => at != null && onPick?.(at)}>
          {children({ width, right, band, x, hover: at })}
        </svg>
      )}
      {at != null && (
        <div className="tip" role="status" style={x(at) > width / 2 ? { right: width - x(at) + 12 } : { left: x(at) + 12 }}>{tip(at)}</div>
      )}
    </div>
  )
}

function Axis({ values, y, width, right, format }) {
  return values.map((v) => (
    <g key={v}>
      <line className={v === 0 ? 'axis' : 'grid'} x1={PAD.left} x2={width - right} y1={y(v)} y2={y(v)} />
      <text x={PAD.left - 8} y={y(v) + 4} textAnchor="end">{format(v)}</text>
    </g>
  ))
}

// Unas pocas etiquetas repartidas, sin que se pisen ni se repitan.
function XLabels({ labels, x, band, height }) {
  const every = Math.max(1, Math.ceil(72 / band))
  return labels.map((text, i) => i % every === 0 && text !== labels[i - every] && <text key={i} x={x(i)} y={height - 6} textAnchor="middle">{text}</text>)
}

const scale = (values, height) => {
  const min = values[0]
  const span = values.at(-1) - min || 1
  return (v) => height - PAD.bottom - ((v - min) / span) * (height - PAD.bottom - PAD.top)
}

// series: [{ id, label, color, points: [{ i, value }] }] sobre un eje X común de `labels`.
export function LineChart({ series, labels, label, tip, format = String, height = 240 }) {
  const all = series.flatMap((s) => s.points.map((p) => p.value))
  const axis = ticks(Math.min(...all), Math.max(...all))
  const y = scale(axis, height)
  const ends = series.map((s) => ({ ...s, end: s.points.at(-1) }))
  // El nombre va al final de cada línea si no se pisan; si no, lo dice la leyenda.
  const apart = ends.every((a, i) => ends.every((b, j) => i === j || Math.abs(y(a.end.value) - y(b.end.value)) >= 14))
  return (
    <Plot height={height} count={labels.length} label={label} tip={tip} right={64}>
      {({ width, right, band, x, hover }) => <>
        <Axis values={axis} y={y} width={width} right={right} format={format} />
        <XLabels labels={labels} x={x} band={band} height={height} />
        {hover != null && <line className="cross" x1={x(hover)} x2={x(hover)} y1={PAD.top} y2={height - PAD.bottom} />}
        {ends.map((s) => (
          <g key={s.id}>
            <polyline fill="none" stroke={s.color} strokeWidth="2" strokeLinejoin="round" strokeLinecap="round" points={s.points.map((p) => `${x(p.i)},${y(p.value)}`).join(' ')} />
            {s.points.filter((p) => p === s.end || p.i === hover).map((p) => <circle key={p.i} className="dot" cx={x(p.i)} cy={y(p.value)} r="4" fill={s.color} />)}
            {apart && <text className="end" x={x(s.end.i) + 9} y={y(s.end.value) + 4}>{s.label}</text>}
          </g>
        ))}
      </>}
    </Plot>
  )
}

// Columnas desde cero, hacia arriba o hacia abajo.
export function ColumnChart({ values, labels, color, label, tip, format = String, steps, unit = 1, onPick, height = 200 }) {
  const axis = ticks(Math.min(0, ...values) / unit, Math.max(0, ...values) / unit, 4, steps).map((v) => v * unit)
  const y = scale(axis, height)
  return (
    <Plot height={height} count={values.length} label={label} tip={tip} onPick={onPick}>
      {({ width, right, band, x, hover }) => {
        const w = Math.max(1, Math.min(24, band - 2))
        const column = (v, i) => {
          const h = Math.abs(y(v) - y(0))
          const r = Math.min(4, w / 2, h)
          const d = v > 0 ? -1 : 1 // la punta redondeada va en el extremo del dato
          return `M${x(i) - w / 2} ${y(0)}v${d * (h - r)}q0 ${d * r} ${r} ${d * r}h${w - 2 * r}q${r} 0 ${r} ${-d * r}v${-d * (h - r)}z`
        }
        return <>
          <Axis values={axis} y={y} width={width} right={right} format={format} />
          <XLabels labels={labels} x={x} band={band} height={height} />
          {values.map((v, i) => v !== 0 && <path key={i} d={column(v, i)} fill={color(v)} opacity={hover == null || hover === i ? 1 : 0.45} />)}
        </>
      }}
    </Plot>
  )
}
