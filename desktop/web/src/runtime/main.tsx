import { StrictMode } from 'react'
import { createRoot } from 'react-dom/client'
import '../design/tokens.css'
import RuntimeApp from './App'

createRoot(document.getElementById('root')!).render(
  <StrictMode>
    <RuntimeApp />
  </StrictMode>,
)
