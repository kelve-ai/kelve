// What a run did, written beside the file as a terminal would write it, in
// the log's line: the file's line number, the verb, the rest, and what came
// back under it. Lines the last run also did are simply there again, what
// came back folded under each; only what's new is written out a line at a
// time, what came back open. When something happens the
// flow has a block for, it says which line handled it; when it has
// nothing, the run stops there. A run that ends has the person who asked's
// line, and what they said to Standard's.

import type { ReactNode } from 'react'
import type { RunEvent, RunView, WhatIfRun } from '../../api/types'
import { lineHTML } from '../../editor/editor'
import { readLine, type Names } from '../../editor/lex'

/** A row of the output: what it is, how long it waits before the next is written, and the line it marks in the gutter (from 0). */
export type Item = { key: string; event: RunEvent; wait: number; line: number | null }

/** A run's rows, each with how long it's shown before the next. */
export function itemsOf(r: RunView): Item[] {
  return r.run.events.map((e, i) => {
    const base = e.kind === 'step' ? (e.by === 'standard' ? 140 : 190) : e.kind === 'happening' ? 520 : e.kind === 'reply' ? 420 : 70
    const wait = e.kind === 'step' && i > 16 ? base * 0.55 : base
    const line = e.line === null ? null : e.line - 1
    return { key: JSON.stringify(e), event: e, wait, line }
  })
}

/** A step as the output writes it: its words without the verb it was written with. */
function stepHTML(text: string, inferred: boolean, names: Names): string {
  const read = readLine(text, names)
  let toks = read.tokens
  if (!inferred) while (toks.length && (toks[0].kind === 'verb' || toks[0].kind === 'punctuation' || !text.slice(toks[0].start, toks[0].end).trim())) toks = toks.slice(1)
  if (!toks.length) return ''
  const from = toks[0].start
  const lead = text.slice(from).length - text.slice(from).trimStart().length
  const rest = text.slice(from + lead)
  return lineHTML(rest, readLine(rest, names))
}

const whoSays = (o: string): ReactNode => {
  const m = /^([A-Za-z][\w-]*): “/.exec(o)
  return m ? (
    <>
      <span className="t-who">{m[1]}</span>
      {o.slice(m[1].length)}
    </>
  ) : (
    o
  )
}

export function Row({ item, names, go, open, fold }: { item: Item; names: Names; go: (line: number) => void; open: boolean; fold: () => void }) {
  const e = item.event
  const d = { '--d': e.depth } as React.CSSProperties
  if (e.kind === 'step') {
    const n = e.line
    const head = (
      <>
        <span className="on">{n ?? ''}</span>
        <span className={`ov t-v t-v-${e.verb}${e.inferred ? ' t-inf' : ''}`}>{e.verb}</span>
        <span className="ot" dangerouslySetInnerHTML={{ __html: stepHTML(e.text, e.inferred, names) }} />
        {e.out.length > 0 ? (
          <button
            type="button"
            className="fx"
            tabIndex={-1}
            aria-expanded={open}
            aria-label="What came back"
            onClick={(ev) => {
              ev.stopPropagation()
              fold()
            }}
          >
            <span className="chev">›</span>
          </button>
        ) : (
          <span className="fx" />
        )}
      </>
    )
    return (
      <>
        <div
          className={`or${e.by === 'standard' ? ' std' : ''}${n !== null ? ' can' : ''}`}
          style={d}
          onClick={(ev) => {
            if ((ev.target as HTMLElement).closest('.fx')) return
            if (n !== null) go(n - 1)
            else if (e.out.length) fold()
          }}
        >
          {head}
        </div>
        {open && e.out.map((o, i) => {
          const last = i === e.out.length - 1
          return (
            <div key={i} className={`ob${e.failed && last ? ' bad' : ''}`} style={d}>
              {e.lamps && last && (
                <span className="lamps" aria-hidden="true">
                  {[...e.lamps].map((c, j) => (
                    <i key={j} className={c === 'r' ? 'red' : ''} />
                  ))}
                </span>
              )}
              {whoSays(o)}
            </div>
          )
        })}
      </>
    )
  }
  if (e.kind === 'happening') {
    const line = e.how === 'flow' ? e.line : null
    return (
      <div className={`oe ${e.how}`} style={d}>
        <b>{e.title}.</b> {e.says}
        <span className="how">
          {e.how === 'flow' && line !== null ? (
            <>
              Handled by your flow,{' '}
              <button type="button" onClick={() => go(line - 1)}>
                line {line}
              </button>
              .
            </>
          ) : e.how === 'standard' ? (
            'Left to the standard way.'
          ) : (
            'Your flow has nothing for this.'
          )}
        </span>
      </div>
    )
  }
  if (e.kind === 'hook') {
    const m = /^(\w+)\s*(.*)$/.exec(e.text.trim())
    const n = e.line ?? 1
    return (
      <button type="button" className="or" style={d} tabIndex={-1} onClick={() => go(n - 1)}>
        <span className="on">{n}</span>
        <span className="ov t-kw">{m?.[1] ?? e.keyword}</span>
        <span className="ot">
          {m?.[2] ?? ''}
          {e.holds === false && <span className="t-cm">{'   not so'}</span>}
        </span>
      </button>
    )
  }
  return (
    <p className="oreply">
      <b>{e.who}</b>
      {e.text}
    </p>
  )
}

/** The task's other courses, after a run that didn't stop: whether the flow handles each, and a way to run it. */
export function WhatIfs({ whatifs, now, run }: { whatifs: WhatIfRun[]; now: string | null; run: (id: string | null) => void }) {
  if (!whatifs.length) return null
  return (
    <div className="wi">
      <h3>What if</h3>
      {whatifs.map((w) => (
        <button key={w.id} type="button" className="wr" aria-current={now === w.id ? 'true' : undefined} onClick={() => run(w.id)}>
          <i />
          <span className="wt">{w.title}</span>
          <span className={`ws${w.how === 'flow' ? ' flow' : ''}`}>
            {w.how === 'flow' ? `handled by your flow, line ${w.line}` : w.how === 'standard' ? 'left to the standard way' : 'does not come up'}
          </span>
        </button>
      ))}
      {now && (
        <button type="button" className="wr" onClick={() => run(null)}>
          <i />
          <span className="wt">The main course</span>
          <span className="ws" />
        </button>
      )}
    </div>
  )
}
