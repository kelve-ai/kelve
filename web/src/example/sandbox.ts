// The sandbox in the example: kelve's answers for the states the gallery
// and the screenshot tests draw, recorded by kelve's own tests from the
// content (crates/core/tests/sandbox.rs writes sandbox.json): the first
// task and the character's file, the lines of a flow changed from the one
// it opened with, and what's offered as it's written. A flow is chosen by
// `?as=` in the example's address (`lesson-1` to `lesson-5`, `stopped`,
// `end`). The folders, what a flow taught and the tries are the example's
// own answers (example.json).

import type { OfferView, TaskView } from '../api/types'
import recorded from './sandbox.json'

type Recorded = {
  tasks: Record<string, TaskView>
  states: Record<string, { task: string; flow: string }>
  offers: Array<{ task: string; flow: string; before: string; answer: OfferView }>
  changed: Array<{ task: string; flow: string; changed: number[] }>
}

const r = recorded as unknown as Recorded

export function exampleSandbox() {
  return {
    tasks: r.tasks,
    /** The flow the state `?as=` names opens with, for a task. */
    state(task: string, as: string | null): { flow: string } | null {
      const s = as ? r.states[as] : undefined
      return s && s.task === task ? { flow: s.flow } : null
    },
    offer(task: string, flow: string, before: string): OfferView {
      return r.offers.find((o) => o.task === task && o.flow === flow && o.before === before)?.answer ?? { offer: '' }
    },
    /** The lines of a flow changed from the file its task opened with. */
    changed(task: string, flow: string): number[] {
      return r.changed.find((p) => p.task === task && p.flow === flow)?.changed ?? []
    },
  }
}
