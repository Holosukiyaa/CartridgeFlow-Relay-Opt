import { StrictMode } from 'react'
import { createRoot } from 'react-dom/client'
import '../design/tokens.css'
import AuthorApp from './App'

createRoot(document.getElementById('root')!).render(
  <StrictMode>
    <AuthorApp />
  </StrictMode>,
)
