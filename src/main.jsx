import { StrictMode } from 'react'
import { createRoot } from 'react-dom/client'
import { openUrl } from '@tauri-apps/plugin-opener'
import './index.css'
import App from './App.jsx'

createRoot(document.getElementById('root')).render(
  <StrictMode>
    <App />
  </StrictMode>,
)

// Los enlaces externos (perfil de tracker.gg, Prime) se abren en el navegador, no dentro de la app.
document.addEventListener('click', (e) => {
  const a = e.target.closest?.('a[href^="http"]')
  if (!a) return
  e.preventDefault()
  openUrl(a.href)
})
