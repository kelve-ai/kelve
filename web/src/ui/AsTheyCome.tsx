// Beside "To start now, tell it: Do kelve's jobs.": a way to have them done
// as they come instead, without asking each time.

import { useState } from 'react'
import { AS_THEY_COME } from '../agentNow'
import { TextLink } from './kit'

/**
 * A line offering the words that have an agent left open do kelve's jobs as
 * they come, copied with a click. `me` when the agent is speaking, as on a
 * debrief.
 */
export function AsTheyCome({ me }: { me?: boolean }) {
  const [copied, setCopied] = useState(false)
  const copy = () => void navigator.clipboard?.writeText(AS_THEY_COME).then(() => setCopied(true), () => {})
  if (copied) {
    return <span className="as-they-come" role="status">{`Copied. Give it to ${me ? 'me' : 'your agent'} in a Claude Code session you leave open.`}</span>
  }
  return (
    <span className="as-they-come">
      {me ? 'Or I can do them as they come: ' : 'Or have your agent do them as they come: '}
      <TextLink onClick={copy}>{me ? 'copy what to tell me' : 'copy what to tell it'}</TextLink>.
    </span>
  )
}
