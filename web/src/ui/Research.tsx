// A `?` line in an answer (boards LoopHandOver and PartHintsAsk): a question
// for the person's agent as they answer, on the question page at the
// hand-over, going deeper, and under a part, there and on the skills page.
// ↵ on it asks; the line under it says faintly that the agent is looking
// into it, or that it waits for one, in the words and colours a draft has;
// what it found lands there, faint, its sources kept. Tab takes it, typing
// writes over it, and Esc lets it go. The editor places it
// (ui/writerParts.ts); this draws it, and asks.

import { useCallback, useEffect, useLayoutEffect, useMemo, useRef, useState } from 'react'
import { createPortal } from 'react-dom'
import { post } from '../api/client'
import type { ResearchAskView } from '../api/types'
import { exampleFound } from '../example/teach'
import { useLoad } from '../useLoad'
import { block, inline, parse } from './markdown'

/** Where research is asked: on a question kelve asked, by its debrief and key, or on the one question under a part. */
export type ResearchAt = { debrief: number; key: string } | { part: number }

/** Whether two questions are the same, however they're spaced or cased (as writerParts has it, which comes with the editor). */
const sameAsk = (a: string, b: string) => a.trim().replace(/\s+/g, ' ').toLowerCase() === b.trim().replace(/\s+/g, ' ').toLowerCase()

/** How long the example's agent takes to look into something. */
const EXAMPLE_LOOKING = 2600

/**
 * The research asked where an answer is written, as it comes: asking, and
 * letting go. In the example, an agent stands in, and `start` is what's drawn.
 */
export function useResearch(at: ResearchAt | null, example?: boolean, start?: ResearchAskView[]) {
  const query = !at ? '' : 'part' in at ? `part=${at.part}` : `debrief=${at.debrief}&key=${encodeURIComponent(at.key)}`
  const loaded = useLoad<ResearchAskView[]>(!example && at ? `/api/teach/research?${query}` : null, ['debriefs', 'asks', 'agent'])
  // Asked here, as kelve answered: shown at once, until the list has it.
  const [asked, setAsked] = useState<ResearchAskView[]>(() => start ?? [])
  const [gone, setGone] = useState<number[]>([])
  const looks = useMemo(() => {
    const all = [...(example ? [] : (loaded.data ?? []))]
    for (const a of asked) if (!all.some((r) => r.id === a.id)) all.push(a)
    return all.filter((r) => !gone.includes(r.id))
  }, [example, loaded.data, asked, gone])
  const latest = useRef(looks)
  latest.current = looks
  const timers = useRef<number[]>([])
  useEffect(() => () => timers.current.forEach((t) => window.clearTimeout(t)), [])

  const ask = useCallback((question: string, written: string) => {
    // Asked already, and not failed: what it finds shows again under the line.
    if (latest.current.some((r) => sameAsk(r.question, question) && !r.failed)) return
    if (example) {
      const id = Date.now()
      setAsked((a) => [...a, { id, question, found: null, looking: true, failed: false }])
      timers.current.push(window.setTimeout(() => setAsked((a) => a.map((r) => (r.id === id ? { ...r, found: exampleFound(question), looking: false } : r))), EXAMPLE_LOOKING))
      return
    }
    if (!at) return
    post<ResearchAskView>('/api/teach/research', { ...at, question, written })
      .then((r) => {
        setAsked((a) => [...a, r])
        loaded.reload()
      })
      .catch(() => {})
  }, [example, at, loaded])

  const forget = useCallback((id: number) => {
    setGone((g) => [...g, id])
    if (!example && at) void post('/api/teach/research/forget', { ...at, id }).catch(() => {})
  }, [example, at])

  return { looks, ask, forget }
}

/** What the agent found, faint, with the keys at the end of its last line. */
function Found({ text }: { text: string }) {
  const blocks = useMemo(() => parse(text), [text])
  const last = blocks[blocks.length - 1]
  const keys = <span className="wr-ks"><kbd>Tab</kbd><kbd>Esc</kbd></span>
  return (
    <div className="wr-found">
      <div className="pcol">
        {blocks.slice(0, -1).map((n, i) => block(n, String(i), false))}
        {last?.type === 'paragraph' ? <p>{inline(last.children, 'last', false)}{keys}</p> : <>{last && block(last, 'last', false)}{keys}</>}
      </div>
    </div>
  )
}

/** One research, as its line shows it. */
function Look({ r }: { r: ResearchAskView }) {
  if (r.found) return <Found text={r.found} />
  if (r.failed) return <span className="wr-said failed" role="status"><span>Your agent couldn’t look into it.</span><span className="wr-ks"><kbd>Esc</kbd></span></span>
  return (
    <span className={`wr-said ${r.looking ? 'drafting' : 'waiting'}`} role="status">
      <span>{r.looking ? 'Your agent is looking into it.' : 'Waiting for your agent to look into it.'}</span>
    </span>
  )
}

/** The research, drawn where the editor placed each; `onDrawn` as each is drawn or changes size, so its line makes room. */
export function Looks({ slots, looks, onDrawn }: { slots: Record<number, HTMLElement>; looks: ResearchAskView[]; onDrawn: () => void }) {
  const drawn = useRef(onDrawn)
  drawn.current = onDrawn
  useLayoutEffect(() => drawn.current())
  useEffect(() => {
    const seen = new ResizeObserver(() => drawn.current())
    for (const el of Object.values(slots)) seen.observe(el)
    return () => seen.disconnect()
  }, [slots])
  return (
    <>
      {Object.entries(slots).map(([id, el]) => {
        const r = looks.find((x) => x.id === Number(id))
        return r && el.isConnected ? createPortal(<Look r={r} />, el, `look${id}`) : null
      })}
    </>
  )
}
