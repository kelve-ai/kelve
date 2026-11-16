// The sandbox (#/sim): its folders of tasks, with the window to itself
// and its title in a rail beside them (Tree.tsx). A task opens when one is
// chosen there (#/sim/<task>): its situation, and the flow to make the
// person's own (Task.tsx); and Try it, its two runs side by side
// (#/sim/<task>/try, Try.tsx). The character's file is written in the
// frame, opened from the quarters (#/quarters/who, Keys.tsx).

import { useEffect, useState } from 'react'
import type { TaskView } from '../../api/types'
import { Loading } from '../../Loader'
import type { PageProps } from '../../routes'
import { CHARACTER, keptFor, task as loadTask } from './data'
import { Keys } from './Keys'
import { TaskPage } from './Task'
import { Tree } from './Tree'
import { TryPage } from './Try'
import '../../editor/editor.css'
import './sandbox.css'
import '../../styles/a3.css'

export function SandboxTree({ example }: PageProps) {
  return <Tree example={example} />
}

export function SandboxTask({ params, example }: PageProps) {
  return <TaskPage key={params.task} id={params.task} example={example} />
}

export function SandboxTry({ params, example }: PageProps) {
  return <TryPage key={params.task} id={params.task} example={example} />
}

/** The character's file, from the quarters: nothing to run. */
export function Character({ example }: PageProps) {
  const [t, setT] = useState<TaskView>()
  const [error, setError] = useState<string>()
  useEffect(() => {
    let live = true
    loadTask(CHARACTER, example).then(
      (v) => {
        if (!live) return
        keptFor(v)
        setT(v)
      },
      (e: Error) => live && setError(e.message),
    )
    return () => {
      live = false
    }
  }, [example])
  if (error) return <Loading error={error} />
  if (!t) return <Loading />
  return <Keys t={t} example={example} />
}
