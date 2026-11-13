import { createRoot } from 'react-dom/client'
import { App } from './App'
import { watchPage } from './api/client'
import './styles/app.css'
import './styles/ui.css'
import './styles/kit.css'
import './styles/shell.css'

// Every screen opens at its top, not where the browser left it.
history.scrollRestoration = 'manual'
watchPage()

createRoot(document.getElementById('root')!).render(<App />)
