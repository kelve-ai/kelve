// What the top of every page has (Header.tsx): light or dark, and a line
// while kelve isn't answering.

import { useEffect, useState } from 'react'
import { onTheme, setTheme, shownTheme } from './theme'
import { useUnanswered } from './useLoad'

/** One line under the top of the page while kelve isn't answering, over what the page already shows. */
export function Unanswered() {
  const line = useUnanswered()
  return line ? <p className="unanswered" role="status">{line}</p> : null
}

/** Light or dark, one click away at the top of every page: a quiet word, the theme it switches to. */
export function ThemeSwitch() {
  const [shown, setShown] = useState(shownTheme)
  useEffect(() => onTheme(() => setShown(shownTheme())), [])
  const next = shown === 'dark' ? 'light' : 'dark'
  return (
    <button type="button" className="theme-switch" onClick={() => setTheme(next)} aria-label={`Switch to the ${next} theme`} title={`Switch to the ${next} theme`}>
      {next === 'dark' ? 'Dark' : 'Light'}
    </button>
  )
}
