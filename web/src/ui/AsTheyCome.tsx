// How what's asked of your agent gets started. A session the person works in
// waits for kelve's jobs and does them as they come (`kelve wait`, which its
// handover asks of it), so the line says it starts in a moment; with none
// waiting, tell your agent "Do kelve's jobs", or leave a session doing them.

import { useEffect, useState } from 'react'
import { AS_THEY_COME } from '../agentNow'
import { useLoad } from '../useLoad'
import { TextLink } from './kit'

/** Whether an agent is doing kelve's jobs as they come: asked again while it is, so the line changes soon after it goes. */
export function useAsTheyCome(): boolean {
  const now = useLoad<{ here: boolean }>('/api/as-they-come', ['agent'])
  const here = !!now.data?.here
  const { reload } = now
  useEffect(() => {
    if (!here) return
    const t = window.setInterval(reload, 20_000)
    return () => window.clearInterval(t)
  }, [here, reload])
  return here
}

/**
 * What's asked of your agent, and how it starts: `soon` with an agent doing
 * kelve's jobs as they come; otherwise `later`, how to start it now, and the
 * way to leave one doing them. `me` when the agent is speaking.
 */
export function JobsNow({ me, later, soon }: { me?: boolean; later: string; soon: string }) {
  if (useAsTheyCome()) return <span className="as-they-come here" role="status">{soon}</span>
  return (
    <>
      {later ? `${later} ` : ''}To start now, tell {me ? 'me' : 'it'} <span className="say-cmd">Do kelve’s jobs</span>. <AsTheyCome me={me} />
    </>
  )
}

/**
 * The way to leave a session doing kelve's jobs as they come, by hand:
 * `/kelve-jobs` in Claude Code, or the words, copied with a click, for any
 * agent. The sessions the person works in do this themselves unless they've
 * turned it off, so it's one quiet line.
 */
export function AsTheyCome({ me }: { me?: boolean }) {
  const [copied, setCopied] = useState(false)
  const copy = () => void navigator.clipboard?.writeText(AS_THEY_COME).then(() => setCopied(true), () => {})
  if (copied) {
    return <span className="as-they-come" role="status">{`Copied. Give it to ${me ? 'me' : 'your agent'} in a session you leave open.`}</span>
  }
  return (
    <span className="as-they-come">
      {'Or leave a session doing them: '}<span className="say-cmd">/kelve-jobs</span>{' in Claude Code, or '}
      <TextLink onClick={copy}>{me ? 'copy what to tell me' : 'copy what to tell it'}</TextLink>.
    </span>
  )
}
