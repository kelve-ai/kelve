// What the sandbox asks kelve, and what the page keeps while it's open.
//
// kelve keeps the sandbox's folders, the person's flow for each task, as
// typed, which it learns from when they Try it, and each try. What this
// browser keeps is its own, in its storage: which tasks were tried here
// and their last try, which folders are closed and the one they're in, and
// how the character's frame was left.
//
// In the example, a task and its flow come from what the sandbox recorded
// (example/sandbox.ts), and everything else from the example's answers,
// with no server.

import { ApiError, changed as tell, get, post, put } from '../../api/client'
import type { AreaView, ChangedView, FlowIn, Imported, ImportedFile, LearntView, LineView, MoveWhere, OfferView, PersonaView, SandboxView, TaskFormat, TaskItem, TaskView, TryView } from '../../api/types'

/** The example's recorded answers: fetched only in the example. */
const recorded = () => import('../../example/sandbox').then((m) => m.exampleSandbox())

// ---------------------------------------------------------------- the calls

export async function areas(example?: boolean): Promise<AreaView[]> {
  return example ? (await recorded()).areas : await get<AreaView[]>('/api/areas')
}

/** The character's file: not a task of the sandbox's, though it's written in the same frame, opened from the quarters. */
export const CHARACTER = 'character'

/** Where a file is kept: a task's flow, or the character. */
const keptAt = (id: string, text: string): [string, object] =>
  id === CHARACTER ? ['/api/persona/character', { character: text }] : [`/api/tasks/${encodeURIComponent(id)}/flow`, { flow: text }]

export async function task(id: string, example?: boolean): Promise<TaskView> {
  if (!example) return get<TaskView>(id === CHARACTER ? '/api/persona/character' : `/api/tasks/${encodeURIComponent(id)}`)
  const t = (await recorded()).tasks[id]
  if (!t) throw new Error('That task isn’t part of the example.')
  // The example's character is its persona's, as written.
  if (id === CHARACTER) return { ...t, flow: (await get<PersonaView>('/api/persona')).character || null }
  return t
}

/** In the example, the flow a state named by `?as=` opens with, whether it's run as it opens, and how many lessons are done. */
export async function exampleState(id: string, as: string | null): Promise<{ flow: string; ran: boolean; shown: number } | null> {
  return (await recorded()).state(id, as)
}

export async function offer(id: string, ask: { flow: string; line: number; before: string }, example?: boolean): Promise<OfferView> {
  if (example) return (await recorded()).offer(id, ask.flow, ask.before)
  return post<OfferView>(`/api/tasks/${encodeURIComponent(id)}/offer`, ask)
}

/** The lines of the flow as it stands changed from the file the task opened with, and how many of the task's lessons it has done. */
export async function changed(id: string, ask: FlowIn, example?: boolean): Promise<ChangedView> {
  if (example) return { changed: (await recorded()).changed(id, ask.flow), lessons: 0 }
  return post<ChangedView>(`/api/tasks/${encodeURIComponent(id)}/changed`, ask)
}

/** Flows typed and not yet kept, by task. */
const unsaved = new Map<string, string>()
let saving = 0
let failing = false
const failingListeners = new Set<(failing: boolean) => void>()

/** Whether a flow couldn't be kept, and is being tried again. */
export const isFailing = () => failing

/** Calls `fn` whenever keeping flows starts failing, or works again. */
export function onFailing(fn: (failing: boolean) => void) {
  failingListeners.add(fn)
  return () => void failingListeners.delete(fn)
}

function setFailing(now: boolean) {
  if (failing === now) return
  failing = now
  failingListeners.forEach((fn) => fn(now))
}

/** Keeps every flow typed and not yet kept, at once; what can't be kept is tried again in a few seconds, until it is. */
export function saveNow(): Promise<void> {
  window.clearTimeout(saving)
  const all = [...unsaved]
  if (!all.length) {
    setFailing(false)
    return Promise.resolve()
  }
  return Promise.all(
    all.map(([id, flow]) =>
      put(...keptAt(id, flow)).then(() => {
        // Typed again meanwhile: that's kept next.
        if (unsaved.get(id) === flow) unsaved.delete(id)
      }),
    ),
  ).then(
    () => (unsaved.size ? saveNow() : setFailing(false)),
    () => {
      setFailing(true)
      saving = window.setTimeout(saveNow, 3000)
    },
  )
}

/** The person's flow, kept as typed: a moment after they stop. */
export function save(id: string, flow: string, example?: boolean) {
  if (example) return
  unsaved.set(id, flow)
  window.clearTimeout(saving)
  saving = window.setTimeout(saveNow, failing ? 3000 : 500)
}

// ---------------------------------------------------------------- the sandbox's folders

/** The folders and tasks, in order. */
export async function sandbox(): Promise<SandboxView> {
  return get<SandboxView>('/api/sandbox')
}

export async function newFolder(name: string, inside: number | null): Promise<SandboxView> {
  return post<SandboxView>('/api/sandbox/folders', { name, in: inside })
}

export async function rename(id: number, name: string): Promise<SandboxView> {
  return put<SandboxView>(`/api/sandbox/${id}/name`, { name })
}

/** Into a folder (none: the top), or before or after something else. */
export async function move(id: number, to: number | null, where: MoveWhere): Promise<SandboxView> {
  return post<SandboxView>(`/api/sandbox/${id}/move`, { to, where })
}

/** Task files into a folder (none: the top), their folders kept. */
export async function importFiles(into: number | null, files: ImportedFile[]): Promise<Imported> {
  const r = await post<Imported>('/api/sandbox/import', { into, files })
  tell('sandbox')
  return r
}

/** Where a folder is exported, as a zip of its task files. */
export const exportHref = (id: number) => `/api/sandbox/${id}/export`

/** The task file format, as "See the format" shows it. */
export async function format(): Promise<TaskFormat> {
  return get<TaskFormat>('/api/sandbox/format')
}

// ---------------------------------------------------------------- Try it, and what was learnt

/** What a task's flow, as it's kept, taught: empty when it hasn't been tried as it is. */
export async function learnt(id: string): Promise<LearntView> {
  return get<LearntView>(`/api/tasks/${encodeURIComponent(id)}/learnt`)
}

/** A line, in the person's own words: kept as theirs, in place of the old. */
export async function changeLine(id: number, sentence: string): Promise<LineView> {
  const l = await put<LineView>(`/api/persona/lines/${id}`, { sentence })
  tell('persona')
  return l
}

/** A line taken out: kept, never given again. */
export async function takeOut(id: number): Promise<void> {
  await post<PersonaView>(`/api/persona/lines/${id}/remove`)
  tell('persona')
}

/**
 * Try it: kelve learns from the person's flow for the task, as kept, then
 * runs their agent on a situation like it, without kelve and with it. The
 * try as it starts; `aTry` follows it.
 */
export async function startTry(task: string): Promise<TryView> {
  await saveNow()
  const v = await post<TryView>('/api/tries', { task, learn: true, fallback: false })
  setFrame({ tried: { ...frameNow().tried, [task]: true }, tries: { ...frameNow().tries, [task]: v.id } })
  return v
}

/** A try as it stands: what was learnt, the situation, each run. */
export async function aTry(id: string): Promise<TryView> {
  return get<TryView>(`/api/tries/${encodeURIComponent(id)}`)
}

/** Whether a task has been tried here. */
export const triedHere = (task: string) => !!frameNow().tried[task]

/** Whether what failed was waiting on a key for kelve's model. */
export const needsKey = (e: unknown) => e instanceof ApiError && e.status === 428

// ---------------------------------------------------------------- what the page keeps

/** A task's flow, as the person left it, and what its last run in the main course showed. */
export type Kept = {
  flow: string
  /** Happenings left to Standard Co.'s way: runs no longer stop at them. */
  left: string[]
  /** The last main-course run reached its end. */
  done: boolean
  /** What that run met, and whether it ended with the flow as it is now: the lessons go by them. */
  met: string[]
  ended: boolean
  /** How many of the task's lessons are done. */
  shown: number
}

const kept = new Map<string, Kept>()
const listeners = new Set<() => void>()

/** Tasks with a run that reached its end here. */
const doneHere = new Set<string>()

/** A task's flow as kelve kept it, or as it opens, and what the page knows of it. */
export function keptFor(t: TaskView): Kept {
  let k = kept.get(t.id)
  if (!k) {
    const flow = t.flow ?? t.start
    const shown = Math.min(t.lessons.length, frameNow().lessons[t.id] ?? 0)
    k = { flow, left: [], done: doneHere.has(t.id), met: [], ended: false, shown }
    kept.set(t.id, k)
  }
  return k
}

/** What's kept for a task, changed. */
export function keep(id: string, change: Partial<Kept>) {
  const k = kept.get(id)
  if (!k) return
  const wasDone = k.done
  Object.assign(k, change)
  if (k.done) doneHere.add(id)
  if (k.done !== wasDone) listeners.forEach((fn) => fn())
}

/** Whether a task is done: run to its end, or for a file of prompts, answered. */
export const isDone = (id: string) => kept.get(id)?.done ?? doneHere.has(id)

/** Calls `fn` whenever a task becomes done, or no longer is. */
export function onDone(fn: () => void) {
  listeners.add(fn)
  return () => void listeners.delete(fn)
}

// ---------------------------------------------------------------- which task, next

/** Whether a task can be opened: made, and for one Dot writes alone, once a task before it in its area is done. */
export function opens(t: TaskItem, area: AreaView): boolean {
  if (t.coming) return false
  if (!t.alone) return true
  const all = area.themes.flatMap((th) => th.tasks)
  return all.slice(0, all.indexOf(t)).some((x) => isDone(x.id))
}

/** The next thing to do in an area: its first task that opens and isn't done; then, the first that opens. */
export function nextIn(area: AreaView, but?: string): TaskItem | null {
  const all = area.themes.flatMap((th) => th.tasks)
  return all.find((t) => t.id !== but && opens(t, area) && !isDone(t.id)) ?? (but ? null : (all.find((t) => opens(t, area)) ?? null))
}

// ---------------------------------------------------------------- how this browser left the frame

/** How the frame was left: the explorer (unset until it's first opened or closed), panes folded, their sizes, and which first-time mark is due. */
export type Frame = {
  explorer: boolean
  folds: Record<string, boolean>
  fold: { lg?: boolean; out?: boolean }
  side: number | null
  lgh: number | null
  /** The first-time mark due next; null once all three have been seen. */
  marks: number | null
  /** How many lessons are done, by task. */
  lessons: Record<string, number>
  /** Tasks tried here: a task counts as done once it has been. */
  tried: Record<string, boolean>
  /** The last try of each task, by the task. */
  tries: Record<string, string>
  /** The sandbox's folders closed, and the one the person is in. */
  closed: number[]
  at: number | null
}

const FRAME_KEY = 'kelve.sandbox'

function readFrame(): Frame {
  const base: Frame = { explorer: false, folds: {}, fold: {}, side: null, lgh: null, marks: 0, lessons: {}, tried: {}, tries: {}, closed: [], at: null }
  try {
    const raw = localStorage.getItem(FRAME_KEY)
    return raw ? { ...base, ...(JSON.parse(raw) as Partial<Frame>) } : base
  } catch {
    return base
  }
}

let frame: Frame | null = null

export function frameNow(): Frame {
  frame ??= readFrame()
  return frame
}

export function setFrame(change: Partial<Frame>) {
  frame = { ...frameNow(), ...change }
  try {
    localStorage.setItem(FRAME_KEY, JSON.stringify(frame))
  } catch {
    // Not kept in this browser: it's as it was next time.
  }
}
