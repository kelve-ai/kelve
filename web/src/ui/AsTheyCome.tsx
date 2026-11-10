// How what's asked of your agent gets started. kelve's jobs session, a session
// of their agent the person leaves open for them, does them as they come
// (`kelve wait`); with none, the command that starts one.

import { useEffect } from 'react'
import { useLoad } from '../useLoad'
import { Copyable, startCommand, useAgentKind, useJobsSession } from './JobsSession'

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
 * What's asked of your agent, and how it starts, in the jobs session's
 * words, as home's jobs line and the first run's jobs step have them:
 * `soon`, or nothing, while a jobs session is on; otherwise `later`, one
 * plain line that nothing is doing kelve's jobs, and the command that
 * starts a session, with Copy.
 */
export function JobsNow({ later, soon, example }: { later?: string; soon?: string; example?: boolean }) {
  const session = useJobsSession(example ? null : undefined)
  const agent = useAgentKind(example)
  if (session?.active) return soon ? <span className="as-they-come here" role="status">{soon}</span> : null
  const { lead, command } = startCommand(agent)
  return (
    <>
      <span className="jobs-now">{later ? `${later} ` : ''}Nothing is doing kelve’s jobs.</span>
      <span className="jobs-now">{lead} <Copyable command={command} /></span>
    </>
  )
}
