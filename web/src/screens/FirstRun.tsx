// The first run (board LoopFirstRun): kelve opens on its first question, on
// the latest work in a language it can score, with nothing to set up first.
// `#/first-run` goes to that question; when none of the person's recent work
// fits, it's the plain screen that says so. The question's page shows which
// work kelve chose and where the answer goes, and once it's answered, the
// jobs step. Meeting the agent comes after the first part holds.

import { useEffect, useState } from 'react'
import type { FirstRunView } from '../api/types'
import { hrefOf } from '../routes'
import { useLoad } from '../useLoad'
import { JobsStep, useAgentKind, useJobsSession } from '../ui/JobsSession'
import { exampleFirstRun, exampleJobs } from '../example/home'

/** Whether the person has left the first run this visit: home then stays
 *  home, rather than going back to it. */
export const firstRunLeft = { now: false }

const asOf = () => new URLSearchParams(location.hash.split('?')[1] ?? '').get('as')

/** The example's `as` for the page that's open: a page that tidies its
 *  address, dropping it, is still drawn as it was opened. */
let opened = { path: location.hash.split('?')[0], as: asOf() }
window.addEventListener('hashchange', () => {
  const path = location.hash.split('?')[0]
  const as = asOf()
  if (path !== opened.path || as !== null) opened = { path, as }
})
const openedAs = () => (location.hash.split('?')[0] === opened.path ? opened.as : asOf())

/** The first run, as kelve chose it: in the example, from `as`. */
export function useFirstRun(example?: boolean, as = asOf()): FirstRunView | null | undefined {
  const loaded = useLoad<FirstRunView | null>(example ? null : '/api/first-run', ['debriefs', 'settings', 'skills'])
  return example ? exampleFirstRun(as) : loaded.data
}

/** `#/first-run`: the first question, or the plain screen when none fits. */
export function FirstRun({ example }: { example?: boolean }) {
  // The example's first question is its debrief, drawn as the first run's.
  const as = asOf() ?? (example ? 'first' : null)
  const first = useFirstRun(example, as)
  const question = first?.debrief != null ? `${hrefOf(`debrief/${first.debrief}`, example)}${example ? `?as=${as}` : ''}` : null
  const to = question ?? (first === null ? hrefOf('', example) : null)
  useEffect(() => {
    if (to) location.replace(to)
  }, [to])
  // Leaving it, by Esc or Home, leaves it for this visit.
  useEffect(() => () => {
    firstRunLeft.now = true
  }, [])
  const none = first?.none
  if (!none) return <main className="fr-plain" aria-busy="true" />
  return (
    <main className="fr-plain">
      <h1>{none.title}</h1>
      {none.lines.map((l) => <p key={l}>{l}</p>)}
      <p className="fr-later">{none.later}</p>
    </main>
  )
}

/** The first run, when this question is its first: with the example's state
 *  as the page was opened, as the page tidies its address. */
function useFirstRunOf(debrief: string, example?: boolean): { first: FirstRunView; as: string | null } | null {
  const [as] = useState(openedAs)
  const first = useFirstRun(example, as)
  if (!first || first.debrief == null || String(first.debrief) !== debrief) return null
  return { first, as }
}

/** Above the first question: the work kelve chose for it. */
export function FirstRunWork({ debrief, example }: { debrief: string; example?: boolean }) {
  const run = useFirstRunOf(debrief, example)?.first.work
  if (!run) return null
  return <p className="fr-wk">{run.lead} <b>{run.title}</b>{run.tail}</p>
}

/** Under the first question, until it's answered: the only thing said of setting up. */
export function FirstRunInto({ debrief, example }: { debrief: string; example?: boolean }) {
  const first = useFirstRunOf(debrief, example)?.first
  if (!first?.skill || first.answered) return null
  return <p className="fr-into">It goes into <b>{first.skill}</b>, your agent’s first skill.</p>
}

/** Under the part the first answer made: the jobs step. */
export function FirstRunJobs({ debrief, example }: { debrief: string; example?: boolean }) {
  const run = useFirstRunOf(debrief, example)
  const session = useJobsSession(example ? exampleJobs(run?.as ?? null) : undefined)
  const agent = useAgentKind(example)
  if (!run?.first.answered) return null
  return <JobsStep session={session} agent={agent} />
}

/**
 * The three of them together, for a page that hasn't a place for each yet:
 * which work, where the answer goes, and once it's answered, the jobs step.
 */
export function FirstRunLines({ debrief, example }: { debrief: string; example?: boolean }) {
  if (!useFirstRunOf(debrief, example)) return null
  return (
    <div className="fr-lines">
      <FirstRunWork debrief={debrief} example={example} />
      <FirstRunInto debrief={debrief} example={example} />
      <FirstRunJobs debrief={debrief} example={example} />
    </div>
  )
}
