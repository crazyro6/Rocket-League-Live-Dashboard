// Dibuja un elemento del overlay en un canvas. El mismo código para el overlay de verdad y
// para el editor de los ajustes, así que lo que se ve al colocarlo es lo que sale.
const C = { bg: '11, 14, 20', text: '#e6e9f0', muted: '#a3adbf', blue: '#3b82f6', orange: '#f59e0b', pos: '#34d399', neg: '#f87171', accent: '#2dd4bf', line: '#242c3d' }
const TEXT = "system-ui, 'Segoe UI', sans-serif"
const NUMS = 'Bahnschrift, system-ui, sans-serif'
const teamColor = (n) => (n === 0 ? C.blue : n === 1 ? C.orange : C.muted)
const signColor = (n) => (n > 0 ? C.pos : n < 0 ? C.neg : C.muted)

const icons = new Map()
function loadIcon(tier) {
  if (!icons.has(tier)) {
    const img = new Image()
    img.src = `${import.meta.env.BASE_URL}ranks/${tier}.png`
    icons.set(tier, img.decode().then(() => img, () => { icons.delete(tier); return null }))
  }
  return icons.get(tier)
}

// k: píxeles por unidad. Las medidas de aquí son píxeles en una pantalla de 1080 de alto.
export async function drawElement(canvas, model, { bg = 0.7, k = 1 }) {
  const tiers = [...new Set((model.rows || [model]).map((r) => r.icon))].filter(Number.isInteger)
  const images = new Map(await Promise.all(tiers.map(async (n) => [n, await loadIcon(n)])))
  const ctx = canvas.getContext('2d', { willReadFrequently: true })
  const width = (text, font) => { ctx.font = font; return ctx.measureText(text).width }
  const { w, h, paint } = LAYOUT[model.type](model, width)
  canvas.width = Math.ceil(w * k)
  canvas.height = Math.ceil(h * k)
  ctx.scale(k, k)
  if (bg > 0) {
    ctx.fillStyle = `rgba(${C.bg}, ${bg})`
    ctx.beginPath()
    ctx.roundRect(0, 0, w, h, 8)
    ctx.fill()
  }
  // Con poco fondo, el texto necesita su propia sombra para leerse sobre el campo.
  if (bg < 0.5) { ctx.shadowColor = 'rgba(0, 0, 0, 0.9)'; ctx.shadowBlur = 4 * k; ctx.shadowOffsetY = k }
  ctx.textBaseline = 'middle'
  paint({
    ctx,
    text(str, x, y, font, color, align = 'left', max) {
      ctx.font = font
      ctx.fillStyle = color
      ctx.textAlign = align
      let s = str
      if (max && ctx.measureText(s).width > max) {
        while (s && ctx.measureText(`${s}…`).width > max) s = s.slice(0, -1)
        s += '…'
      }
      ctx.fillText(s, x, y)
    },
    icon(tier, x, y, size) {
      const img = images.get(tier)
      if (!img) return
      const r = Math.min(size / img.naturalWidth, size / img.naturalHeight)
      ctx.drawImage(img, x + (size - img.naturalWidth * r) / 2, y + (size - img.naturalHeight * r) / 2, img.naturalWidth * r, img.naturalHeight * r)
    },
    rect(x, y, w, h, color, radius = 0) { ctx.fillStyle = color; ctx.beginPath(); ctx.roundRect(x, y, w, h, radius); ctx.fill() },
  })
}

const PAD = 12
const NAME = `600 15px ${TEXT}`
const SMALL = `12px ${TEXT}`
const HEAD = `11px ${TEXT}`
const CELL = `600 16px ${NUMS}`
const MAX_NAME = 170

const LAYOUT = {
  players({ columns, icons: hasIcons, rows }, width) {
    const nameX = PAD + 6 + (hasIcons ? 42 : 0)
    const nameW = Math.min(MAX_NAME, Math.max(...rows.map((r) => Math.max(width(r.name, NAME), width(r.sub, SMALL)))))
    const cols = columns.map((c, i) => Math.max(width(c, HEAD), ...rows.map((r) => width(r.cells[i], CELL))))
    const head = columns.length > 1 ? 18 : 0
    const rowH = rows.some((r) => r.sub) ? 42 : 28
    const gapAt = rows.findIndex((r, i) => i && r.team !== rows[i - 1].team)
    const w = nameX + nameW + cols.reduce((sum, c) => sum + 16 + c, 0) + PAD
    const h = 6 + head + rows.length * rowH + (gapAt > 0 ? 8 : 0) + 6
    return { w, h, paint({ text, icon, rect }) {
      const right = cols.map((_, i) => nameX + nameW + cols.slice(0, i + 1).reduce((sum, c) => sum + 16 + c, 0))
      if (head) columns.forEach((c, i) => text(c, right[i], 6 + head / 2, HEAD, C.muted, 'right'))
      rows.forEach((r, i) => {
        const y = 6 + head + i * rowH + (gapAt > 0 && i >= gapAt ? 8 : 0)
        const mid = y + rowH / 2
        rect(PAD - 4, y + 5, 3, rowH - 10, teamColor(r.team), 1.5)
        if (r.icon != null) icon(r.icon, PAD + 6, mid - 17, 34)
        const up = r.boost != null ? 2 : 0
        text(r.name, nameX, r.sub ? mid - 9 - up : mid - up, NAME, r.me ? C.accent : C.text, 'left', nameW)
        if (r.sub) text(r.sub, nameX, mid + 9 - up, SMALL, C.muted, 'left', nameW)
        if (r.boost != null) {
          rect(nameX, y + rowH - 6, nameW, 3, C.line, 1.5)
          if (r.boost) rect(nameX, y + rowH - 6, nameW * r.boost / 100, 3, '#fb923c', 1.5)
        }
        r.cells.forEach((c, j) => text(c, right[j], mid, CELL, columns[j] === 'MMR' ? C.accent : c === '0' ? C.muted : C.text, 'right'))
      })
    } }
  },

  session({ icon: tier, mmr, net, label, record, streak, graph }, width) {
    const BIG = `700 28px ${NUMS}`
    const MID = `700 17px ${NUMS}`
    const x0 = PAD + (tier != null ? 52 : 0)
    const top = [mmr && [mmr, BIG, C.text], net && [net.text, mmr ? MID : BIG, signColor(net.sign)]].filter(Boolean)
    const bottom = [
      label && [[label, C.muted]],
      record && [[String(record[0]), C.pos], ['–', C.muted], [String(record[1]), C.neg]],
      streak && [[streak.text, signColor(streak.sign)]],
    ].filter(Boolean)
    const SUB = `600 13px ${TEXT}`
    const topW = top.reduce((sum, [s, font], i) => sum + (i ? 8 : 0) + width(s, font), 0)
    const bottomW = bottom.reduce((sum, parts, i) => sum + (i ? 12 : 0) + parts.reduce((n, [s]) => n + width(s, SUB), 0), 0)
    const w = Math.max(x0 + Math.max(topW, bottomW) + PAD, graph ? 220 : 0)
    const line1 = top.length ? 32 : 0
    const line2 = bottom.length ? 20 : 0
    const body = Math.max(line1 + line2, tier != null ? 44 : 0)
    const h = 8 + body + (graph ? 46 : 0) + 8
    return { w, h, paint({ ctx, text, icon }) {
      if (tier != null) icon(tier, PAD - 2, 8 + body / 2 - 22, 44)
      const y0 = 8 + (body - line1 - line2) / 2
      let x = x0
      top.forEach(([s, font, color], i) => {
        text(s, x, y0 + line1 / 2 + (i ? 3 : 0), font, color)
        x += width(s, font) + 8
      })
      x = x0
      for (const parts of bottom) {
        for (const [s, color] of parts) { text(s, x, y0 + line1 + line2 / 2, SUB, color); x += width(s, SUB) }
        x += 12
      }
      if (graph) {
        const min = Math.min(...graph)
        const range = Math.max(...graph) - min || 1
        const at = (v, i) => [PAD + i * (w - PAD * 2) / (graph.length - 1), 8 + body + 10 + (1 - (v - min) / range) * 32]
        ctx.strokeStyle = signColor(graph.at(-1) - graph[0])
        ctx.lineWidth = 2
        ctx.lineJoin = 'round'
        ctx.beginPath()
        graph.forEach((v, i) => ctx.lineTo(...at(v, i)))
        ctx.stroke()
      }
    } }
  },

  score({ blue, orange, clock }, width) {
    const BIG = `700 34px ${NUMS}`
    const CLOCK = `600 20px ${NUMS}`
    const side = Math.max(24, width(String(blue), BIG), width(String(orange), BIG))
    const mid = clock ? Math.max(48, width(clock, CLOCK)) : 0
    const w = PAD * 2 + side * 2 + mid + 24
    return { w, h: 48, paint({ text }) {
      text(String(blue), PAD + side / 2, 25, BIG, C.blue, 'center')
      text(clock || '–', w / 2, 25, CLOCK, clock ? C.text : C.muted, 'center')
      text(String(orange), w - PAD - side / 2, 25, BIG, C.orange, 'center')
    } }
  },

  feed({ rows }, width) {
    const FONT = `14px ${TEXT}`
    const w = PAD * 2 + 26 + Math.max(...rows.map((r) => Math.min(300, width(r.text, FONT)) + (r.detail ? 12 + width(r.detail, SMALL) : 0)))
    return { w, h: 12 + rows.length * 24, paint({ text }) {
      rows.forEach((r, i) => {
        const y = 6 + i * 24 + 12
        text(r.icon, PAD, y, FONT, C.text)
        text(r.text, PAD + 26, y, FONT, r.team === 0 ? '#7fb0ff' : r.team === 1 ? '#ffc15c' : C.text, 'left', 300)
        if (r.detail) text(r.detail, w - PAD, y, SMALL, C.muted, 'right')
      })
    } }
  },
}
