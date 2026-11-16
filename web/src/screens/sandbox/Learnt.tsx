// What the agent learnt from a flow, in a panel: every line in full, each
// marked New or Updated, an updated one with the words it had struck
// through. Change puts a line in the person's own words (kelve reads it as
// a line and checks it before keeping it, as theirs); Take it out means
// it's never given again. Pointing at a line lights the flow's lines it
// came from.

import { useState } from 'react'
import type { LearntLine, LearntView, LineView } from '../../api/types'
import { Key } from '../../ui/Key'
import { Side } from '../../ui/Side'
import { changeLine, takeOut } from './data'

/** How many lines a flow added and updated, in words: "3 lines added to Pip, 1 updated", or "1 line updated". */
export function counted(v: LearntView, name: string): string {
  const added = v.added ? `${v.added} line${v.added === 1 ? '' : 's'} added to ${name}` : ''
  const updated = v.updated ? (v.added ? `${v.updated} updated` : `${v.updated} line${v.updated === 1 ? '' : 's'} updated`) : ''
  return [added, updated].filter(Boolean).join(', ')
}

type Item = LearntLine & { now: 'new' | 'updated' | 'theirs' | 'out' }

/** A line in full: its sentence, and their reason, as the agent is given it. */
export function inFull(l: LineView): string {
  const why = l.reason.trim()
  return why ? `${l.sentence} Their reason: ${/[.!?]$/.test(why) ? why : `${why}.`}` : l.sentence
}

function One({ item, light, change }: { item: Item; light: (from: number[] | null) => void; change: (i: Item) => void }) {
  const [editing, setEditing] = useState<string | null>(null)
  const [said, setSaid] = useState<string | null>(null)
  const label = item.now === 'out' ? 'Taken out' : item.now === 'theirs' ? 'In your words' : item.now === 'new' ? 'New' : 'Updated'
  const keep = () => {
    const v = (editing ?? '').trim()
    if (!v || v === inFull(item.line)) {
      setEditing(null)
      return
    }
    changeLine(item.line.id, v).then(
      (line) => {
        setEditing(null)
        setSaid(null)
        change({ ...item, line, now: 'theirs' })
      },
      (e: Error) => setSaid(e.message),
    )
  }
  return (
    <li className="cl-i" tabIndex={0} onMouseEnter={() => light(item.from)} onMouseLeave={() => light(null)} onFocus={() => light(item.from)} onBlur={() => light(null)}>
      <span className={`cl-k ${item.now}`}>{label}</span>
      {editing === null ? (
        <p className={`cl-l${item.now === 'out' ? ' gone' : ''}`}>{inFull(item.line)}</p>
      ) : (
        <textarea
          className="cl-ed"
          aria-label="The line, in your words"
          value={editing}
          rows={Math.max(2, Math.ceil(editing.length / 52))}
          autoFocus
          onFocus={(e) => e.currentTarget.setSelectionRange(e.currentTarget.value.length, e.currentTarget.value.length)}
          onChange={(e) => setEditing(e.currentTarget.value)}
          onKeyDown={(e) => {
            if (e.key === 'Enter' && !e.shiftKey && !e.altKey && !e.metaKey && !e.ctrlKey) {
              e.preventDefault()
              keep()
            }
            if (e.key === 'Escape') {
              e.preventDefault()
              e.stopPropagation()
              setEditing(null)
              setSaid(null)
            }
          }}
        />
      )}
      {item.is === 'updated' && item.old && item.now !== 'out' && editing === null && (
        <p className="cl-was">
          <span>Was</span> <s>{item.old}</s>
        </p>
      )}
      {said && (
        <p className="cl-said" role="alert">
          {said}
        </p>
      )}
      {item.now !== 'out' && (
        <p className="cl-a">
          {editing === null ? (
            <>
              <button type="button" className="lk" onClick={() => setEditing(inFull(item.line))}>
                Change
              </button>
              <button type="button" className="lk" onClick={() => void takeOut(item.line.id).then(() => change({ ...item, now: 'out' }), (e: Error) => setSaid(e.message))}>
                Take it out
              </button>
            </>
          ) : (
            <>
              <button type="button" className="lk keep" onClick={keep}>
                Keep
                <Key k="↵" />
              </button>
              <button
                type="button"
                className="lk"
                onClick={() => {
                  setEditing(null)
                  setSaid(null)
                }}
              >
                Never mind
                <Key k="esc" />
              </button>
            </>
          )}
        </p>
      )}
    </li>
  )
}

export function Learnt({ view, name, light, onClose }: { view: LearntView; name: string; light: (from: number[] | null) => void; onClose: () => void }) {
  const [items, setItems] = useState<Item[]>(() =>
    view.lines.map((l) => ({ ...l, now: l.line.state === 'removed' ? 'out' : l.is === 'new' ? 'new' : 'updated' })),
  )
  return (
    <Side
      title={`What ${name} learnt`}
      onClose={() => {
        light(null)
        onClose()
      }}
    >
      <p className="panel-one">
        {items.length === 1 ? 'This line is' : 'These lines are'} now part of {name}, in these words. If kelve misread you, change it.
      </p>
      <ol className="cl">
        {items.map((it, i) => (
          <One key={it.line.id} item={it} light={light} change={(x) => setItems((all) => all.map((y, j) => (j === i ? x : y)))} />
        ))}
      </ol>
    </Side>
  )
}
