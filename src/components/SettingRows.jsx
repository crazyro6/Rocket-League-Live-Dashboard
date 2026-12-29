// Las filas de los ajustes, comunes a todas las secciones.
export function Row({ label, help, children }) {
  return (
    <div className="set-row">
      <div><div className="set-label">{label}</div>{help && <p>{help}</p>}</div>
      <div className="set-control">{children}</div>
    </div>
  )
}

export function Switch({ label, help, checked, onChange, disabled }) {
  return (
    <label className="set-row">
      <div><div className="set-label">{label}</div>{help && <p>{help}</p>}</div>
      <input type="checkbox" role="switch" className="switch" checked={checked} disabled={disabled} onChange={(e) => onChange(e.target.checked)} />
    </label>
  )
}

export function Choice({ label, help, value, options, onChange }) {
  return (
    <Row label={label} help={help}>
      <div className="tabs" role="group" aria-label={label}>
        {options.map(([v, text]) => (
          <button key={v} type="button" className={v === value ? 'tab active' : 'tab'} aria-pressed={v === value} onClick={() => onChange(v)}>{text}</button>
        ))}
      </div>
    </Row>
  )
}
