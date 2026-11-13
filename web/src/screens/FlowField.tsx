// The sandbox's editor (editor/), outside a task: "Who is Dot?" in the
// quarters, a prompt a line, and what the agent should have done instead,
// in the log, one line of a flow. Coloured as a flow is, with the same
// offers after a pause.

import { useEffect, useRef } from 'react'
import { Editor } from '../editor/editor'
import { lex, type Names } from '../editor/lex'
import '../editor/editor.css'

export function FlowField({ value, label, rows, names, change, enter, suggest, focus }: {
  value: string
  label: string
  rows: number
  names: Names
  change?: (text: string) => void
  /** One line: return gives it. */
  enter?: (text: string) => void
  suggest?: (text: string, n: number, before: string) => Promise<string>
  focus?: boolean
}) {
  const host = useRef<HTMLDivElement>(null)
  const ed = useRef<Editor | null>(null)
  const latest = useRef({ change, enter, suggest })
  latest.current = { change, enter, suggest }
  useEffect(() => {
    if (!host.current) return
    const e = new Editor(host.current, {
      value,
      label,
      rows,
      lex: (text) => lex(text, names),
      suggest: suggest ? (text, n, before) => latest.current.suggest?.(text, n, before) ?? Promise.resolve('') : undefined,
      change: (text) => latest.current.change?.(text),
      ...(enter ? { enter: () => latest.current.enter?.(e.value) } : {}),
    })
    ed.current = e
    if (focus) e.focus('end')
    return () => {
      e.dispose()
      ed.current = null
    }
    // Made once; what it's told after comes through `latest`.
  }, [])
  // Written elsewhere (kept, or cleared): the field shows it, unless it's being written in.
  useEffect(() => {
    const e = ed.current
    if (e && e.value !== value && document.activeElement !== e.ta) e.replace(value)
  }, [value])
  return <div className="flow-field" ref={host} />
}
