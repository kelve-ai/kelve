// What the top of every page has (Header.tsx) under it: a line while kelve
// isn't answering, and one once it has stopped, with `kelve` to copy.

import { useEffect, useState } from 'react'
import { isStopped, onStopped } from './api/client'
import { useUnanswered } from './useLoad'

/** `kelve`, to copy: it says Copied for a moment. */
function CopyKelve() {
  const [copied, setCopied] = useState(false)
  useEffect(() => {
    if (!copied) return
    const t = window.setTimeout(() => setCopied(false), 1600)
    return () => window.clearTimeout(t)
  }, [copied])
  return (
    <button type="button" className="copyw" title="Copy" onClick={() => void navigator.clipboard?.writeText('kelve').then(() => setCopied(true), () => {})}>
      {copied ? 'Copied' : 'kelve'}
    </button>
  )
}

/**
 * One line under the top of the page, over what the page already shows:
 * once kelve has stopped, how to open it again; while it isn't answering,
 * that it isn't. None while everything answers.
 */
export function Unanswered() {
  const line = useUnanswered()
  const [stopped, setStopped] = useState(isStopped)
  useEffect(() => onStopped(() => setStopped(isStopped())), [])
  if (stopped) {
    return (
      <p className="unanswered" role="status">
        kelve has stopped. Run <CopyKelve /> to open it again.
      </p>
    )
  }
  return line ? <p className="unanswered" role="status">{line}</p> : null
}
