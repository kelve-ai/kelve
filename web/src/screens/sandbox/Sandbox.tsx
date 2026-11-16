// The sandbox (#/sim): it always opens on its areas, beside the room. A task
// opens only when one is chosen there or in the explorer (#/sim/<task>), in
// a frame with the window to itself, and beside it, Standard Co.'s
// (#/sim/<task>/beside). The character's file is written in the same frame,
// opened from the quarters (#/quarters/who).

import { useEffect, useState, type ReactNode } from 'react'
import { onChange } from '../../api/client'
import type { AreaView } from '../../api/types'
import { Loading } from '../../Loader'
import type { PageProps } from '../../routes'
import { Areas } from './Areas'
import { areas as loadAreas, CHARACTER, onDone } from './data'
import { TaskPage } from './Task'
import '../../editor/editor.css'
import './sandbox.css'

/** The areas, loaded, again as the sandbox's tree changes, and drawn again when a task becomes done: what opens next changes. */
function WithAreas({ example, children }: { example?: boolean; children: (areas: AreaView[]) => ReactNode }) {
  const [areas, setAreas] = useState<AreaView[]>()
  const [error, setError] = useState<string>()
  const [, setDone] = useState(0)
  useEffect(() => onDone(() => setDone((n) => n + 1)), [])
  useEffect(() => {
    const load = () => void loadAreas(example).then(setAreas, (e: Error) => setError(e.message))
    load()
    return example ? undefined : onChange(['sandbox'], load)
  }, [example])
  if (error) return <Loading error={error} />
  if (!areas) return <Loading />
  return <>{children(areas)}</>
}

export function SandboxAreas({ example }: PageProps) {
  return <WithAreas example={example}>{(areas) => <Areas areas={areas} example={example} />}</WithAreas>
}

export function SandboxTask({ params, example }: PageProps) {
  return <WithAreas example={example}>{(areas) => <TaskPage key={params.task} id={params.task} beside={false} areas={areas} example={example} />}</WithAreas>
}

/** The character's file, from the quarters: no areas, no explorer, nothing to run. */
export function Character({ example }: PageProps) {
  return <TaskPage id={CHARACTER} beside={false} areas={[]} example={example} />
}

export function SandboxBeside({ params, example }: PageProps) {
  return <WithAreas example={example}>{(areas) => <TaskPage key={params.task} id={params.task} beside areas={areas} example={example} />}</WithAreas>
}
