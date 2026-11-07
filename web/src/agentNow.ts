// Whether your agent is working, for the line at the top of the reader, and
// what to say to it to have it do what's waiting.

import { useEffect } from 'react'
import type { AgentNow } from './api/types'
import { useLoad, type Loaded } from './useLoad'

/** What to say to your agent to have it do what's waiting. */
export const DO_WAITING = 'Do kelve’s jobs.'

/** How to start what's waiting, wherever something is asked of your agent. */
export const START_NOW = `To start now, tell it: ${DO_WAITING}`

/** Whether your agent is working, asked for again when it stops counting as working, so the line says so on time. */
export function useAgentNow(): Loaded<AgentNow> {
  const now = useLoad<AgentNow>('/api/working', ['asks', 'agent'])
  const { working, workingUntil } = now.data ?? {}
  const { reload } = now
  useEffect(() => {
    if (!working || workingUntil == null) return
    const t = window.setTimeout(reload, Math.max(0, workingUntil - Date.now()) + 1000)
    return () => window.clearTimeout(t)
  }, [working, workingUntil, reload])
  return now
}
