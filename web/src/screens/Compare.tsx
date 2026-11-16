// Compare with standard (#/quarters/compare, or …/compare/<task>), from the
// quarters: the same side by side as Try it, on a task the person chooses,
// starting with the last one tried that taught something, using everything
// the agent has learnt, and learning nothing. It arrives as Try it's does,
// a part at a time; one made already for the same flow and lines comes at
// once.

import { useEffect, useState } from 'react'
import type { SandboxNode, TaskView } from '../api/types'
import { hrefOf, type PageProps } from '../routes'
import { useName } from './sandbox/Around'
import { compare, sandbox, task as loadTask } from './sandbox/data'
import { Pair, useTry } from './sandbox/Try'

/** Every task in the sandbox, in order, by its id and its file's name. */
function tasksIn(nodes: SandboxNode[], out: Array<{ task: string; name: string }> = []) {
  for (const n of nodes) {
    if (n.task) out.push({ task: n.task, name: n.name })
    tasksIn(n.kids, out)
  }
  return out
}

export function Compare({ params, example }: PageProps) {
  const asked = params.task ?? null
  const name = useName()
  const [tasks, setTasks] = useState<Array<{ task: string; name: string }>>([])
  const [tryId, setTryId] = useState<string>()
  const [said, setSaid] = useState<string | null>(null)
  const [t, setT] = useState<TaskView>()
  const { view, missing } = useTry(tryId, example)
  const on = view?.task ?? asked

  useEffect(() => {
    void sandbox().then((v) => setTasks(tasksIn(v.tree)), () => {})
  }, [])
  useEffect(() => {
    setSaid(null)
    if (example) return setTryId('example')
    compare(asked).then(
      (v) => setTryId(v.id),
      (e: Error) => setSaid(e.message),
    )
  }, [asked, example])
  useEffect(() => {
    if (on) void loadTask(on, example).then(setT, () => {})
  }, [on, example])

  const theirs = (t?.flow ?? t?.start ?? '').split('\n')
  return (
    <article className="pg full" aria-label="Compare with standard">
      <div className="pg-body">
        <p className="cmp-on">
          Compare with standard on{' '}
          <select aria-label="The task to compare on" value={on ?? ''} onChange={(e) => (location.hash = hrefOf(`quarters/compare/${encodeURIComponent(e.target.value)}`, example))}>
            {!on && <option value="" />}
            {tasks.map((x) => (
              <option key={x.task} value={x.task}>
                {x.name}
              </option>
            ))}
          </select>
        </p>
        {said || missing ? (
          <p className="try-said" role="alert">
            {said ?? missing}
          </p>
        ) : (
          <Pair view={view} theirs={theirs} name={name} example={example} />
        )}
      </div>
    </article>
  )
}
