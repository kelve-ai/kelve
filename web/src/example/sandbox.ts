// The sandbox in the example: kelve's answers for the states the gallery
// and the screenshot tests draw, recorded by kelve's own tests from the
// content and the world (crates/core/tests/sandbox.rs writes
// sandbox.json), and the character's file. Chosen by `?as=` in the
// example's address: the tutorial at each lesson (`lesson-1` to
// `lesson-5`), without its block and stopped (`stopped`), and run to its end
// (`end`).

import type { AreaView, BesideRow, OfferView, RunView, TaskView } from '../api/types'
import recorded from './sandbox.json'

type Recorded = {
  areas: AreaView[]
  tasks: Record<string, TaskView>
  states: Record<string, { task: string; flow: string; ran: boolean; shown: number }>
  offers: Array<{ task: string; flow: string; before: string; answer: OfferView }>
  runs: Array<{ task: string; flow: string; whatif: string | null; answer: RunView }>
  beside: Array<{ task: string; flow: string; rows: BesideRow[] }>
  changed: Array<{ task: string; flow: string; changed: number[] }>
}

const r = recorded as unknown as Recorded

export function exampleSandbox() {
  return {
    areas: r.areas,
    tasks: r.tasks,
    /** The state `?as=` names, for a task: the flow it opens with, whether it's run as it opens, and how many lessons are done. */
    state(task: string, as: string | null): { flow: string; ran: boolean; shown: number } | null {
      const s = as ? r.states[as] : undefined
      return s && s.task === task ? { flow: s.flow, ran: s.ran, shown: s.shown } : null
    },
    offer(task: string, flow: string, before: string): OfferView {
      return r.offers.find((o) => o.task === task && o.flow === flow && o.before === before)?.answer ?? { offer: '' }
    },
    run(task: string, flow: string, whatif: string | null): RunView | null {
      return r.runs.find((x) => x.task === task && x.flow === flow && x.whatif === whatif)?.answer ?? null
    },
    beside(task: string, flow: string): BesideRow[] {
      return r.beside.find((b) => b.task === task && b.flow === flow)?.rows ?? []
    },
    /** The lines of a flow changed from the file its task opened with. */
    changed(task: string, flow: string): number[] {
      return r.changed.find((p) => p.task === task && p.flow === flow)?.changed ?? []
    },
  }
}
