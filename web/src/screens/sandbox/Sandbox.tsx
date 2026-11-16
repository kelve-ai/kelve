// The sandbox (#/sim): its folders of tasks, with the window to itself
// and its title in a rail beside them (Tree.tsx). A task opens when one is
// chosen there (#/sim/<task>): its situation, and the flow to make the
// person's own (Task.tsx); and Try it, its two runs side by side
// (#/sim/<task>/try, Try.tsx).

import type { PageProps } from '../../routes'
import { TaskPage } from './Task'
import { Tree } from './Tree'
import { TryPage } from './Try'
import '../../editor/editor.css'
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
