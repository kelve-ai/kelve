// What a task's page and its Try it share: where the task is in the
// sandbox (its file's name, and the tasks either side of it in its
// folder), the top bar's left with them, the slim bar under the page, and
// the keys that work wherever focus is.

import { useEffect, useRef, useState, type ReactNode } from 'react'
import { onChange } from '../../api/client'
import type { LearntView, PersonaView, SandboxNode } from '../../api/types'
import { hrefOf } from '../../routes'
import { Key } from '../../ui/Key'
import { InTop } from '../../ui/TopBar'
import { useLoad } from '../../useLoad'
import { sandbox } from './data'
import { counted } from './Learnt'

const mac = typeof navigator !== 'undefined' && /Mac|iPhone|iPad/.test(navigator.platform || navigator.userAgent)

/** Try it's key, and Next's, as they're shown. */
export const TRY_KEY = mac ? '⌘↵' : 'ctrl ↵'
export const NEXT_KEY = mac ? '⌥↵' : 'alt ↵'

/** The task that teaches the walkthrough: kelve's first. */
export const FIRST = 'your-first-flow'

/** A task, by its id and its file's name. */
export type Near = { task: string; name: string }

/** Where a task is: its file's name, its folder's, and the tasks either side of it there. */
export type Around = { name: string; folder: string | null; prev: Near | null; next: Near | null }

function aroundIn(tree: SandboxNode[], id: string): Around | null {
  let out: Around | null = null
  const walk = (kids: SandboxNode[], folder: SandboxNode | null) => {
    const tasks = kids.filter((k) => k.task)
    const i = tasks.findIndex((k) => k.task === id)
    if (i >= 0 && !out) {
      const near = (k?: SandboxNode): Near | null => (k?.task ? { task: k.task, name: k.name } : null)
      out = { name: tasks[i].name, folder: folder?.name ?? null, prev: near(tasks[i - 1]), next: near(tasks[i + 1]) }
    }
    for (const k of kids) if (!k.task) walk(k.kids, k)
  }
  walk(tree, null)
  return out
}

/** Where a task is in the sandbox, kept current as the sandbox changes. */
export function useAround(id: string, example?: boolean): Around | null {
  const [a, setA] = useState<Around | null>(null)
  useEffect(() => {
    const load = () => void sandbox().then((v) => setA(aroundIn(v.tree, id)), () => {})
    load()
    return example ? undefined : onChange(['sandbox'], load)
  }, [id, example])
  return a
}

/** The agent's name, as the person gave it. */
export function useName(): string {
  const name = useLoad<PersonaView>('/api/persona', ['persona']).data?.name?.trim()
  return name || 'your agent'
}

/** The top bar's left: the task's file name, which goes back to the sandbox, and the tasks either side of it. */
export function TaskHead({ around, example }: { around: Around | null; example?: boolean }) {
  if (!around) return null
  const link = (n: Near | null, sign: string, said: string) =>
    n ? (
      <a href={hrefOf(`sim/${encodeURIComponent(n.task)}`, example)} title={n.name} aria-label={`${said}: ${n.name}`}>
        {sign}
      </a>
    ) : (
      <i aria-hidden="true">{sign}</i>
    )
  return (
    <InTop at="meta">
      <a className="fname" href={hrefOf('sim', example)} title={`In ${around.folder ?? 'the sandbox'}`}>
        {around.name}
      </a>
      <span className="pnx">
        {link(around.prev, '‹', 'Before')}
        {link(around.next, '›', 'Next')}
      </span>
    </InTop>
  )
}

/** Where Next goes: the next task in the folder, or back to the sandbox. */
export const nextHref = (around: Around | null, example?: boolean) => hrefOf(around?.next ? `sim/${encodeURIComponent(around.next.task)}` : 'sim', example)

/**
 * The slim bar under the page, over blank page: what the flow taught, a
 * hint, and Next once the task's been tried. None when none of them apply.
 */
export function Bar({ learnt, nothing, name, hint, next, open, children }: {
  learnt: LearntView | null
  /** Tried, and it taught nothing new. */
  nothing: boolean
  name: string
  hint: ReactNode
  next: { href: string; last: boolean } | null
  open: () => void
  children?: ReactNode
}) {
  const count = learnt && learnt.added + learnt.updated > 0 ? counted(learnt, name) : ''
  if (!count && !nothing && !hint && !next && children == null) return null
  return (
    <aside className="bar" aria-live="polite" aria-label="What’s next">
      {count && (
        <button type="button" className="bar-c" onClick={open}>
          {count}
          <span className="chev" aria-hidden="true">
            ›
          </span>
        </button>
      )}
      {!count && nothing && <span className="bar-h">Nothing new for {name}: this is how Standard Co.’s agent works already.</span>}
      {hint && <span className="bar-h">{hint}</span>}
      {children}
      {next && (
        <a className="next" href={next.href} aria-keyshortcuts="Alt+Enter">
          {next.last ? 'Back to the sandbox' : 'Next'}
          <Key k={NEXT_KEY} />
        </a>
      )}
    </aside>
  )
}

/**
 * The keys that work wherever focus is, on the flow, the page or a panel,
 * and type nothing: ⌘↵ tries it, ⌥↵ goes on, escape leaves (once there's
 * nothing open to close first), and ? opens Language, except while
 * writing, where it's a question mark.
 */
export function usePageKeys(on: { tryIt?: () => void; next?: () => boolean; leave: () => boolean; language?: () => void }) {
  const latest = useRef(on)
  latest.current = on
  useEffect(() => {
    const key = (e: KeyboardEvent) => {
      if (e.defaultPrevented || e.isComposing) return
      const o = latest.current
      const panel = document.body.classList.contains('panel-open')
      if (e.key === 'Enter' && !e.shiftKey) {
        if ((e.metaKey || e.ctrlKey) && !e.altKey && o.tryIt) {
          e.preventDefault()
          e.stopPropagation()
          o.tryIt()
          return
        }
        if (e.altKey && !e.metaKey && !e.ctrlKey && o.next?.()) {
          e.preventDefault()
          e.stopPropagation()
        }
        return
      }
      if (panel) return
      if (e.key === 'Escape' && !e.metaKey && !e.ctrlKey && !e.altKey) {
        if (o.leave()) {
          e.preventDefault()
          e.stopPropagation()
        }
        return
      }
      const writing = e.target instanceof HTMLElement && !!e.target.closest('input, textarea, select, [contenteditable="true"]')
      if (e.key === '?' && !writing && o.language) {
        e.preventDefault()
        o.language()
      }
    }
    document.addEventListener('keydown', key, true)
    return () => document.removeEventListener('keydown', key, true)
  }, [])
}
