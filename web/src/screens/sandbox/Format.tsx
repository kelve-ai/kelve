// "See the format": what a task file is, kelve's first task as its file,
// the moments a task can bring up, and, last, how to have the person's
// coding agent write one, with the words to copy.

import { useEffect, useState } from 'react'
import type { TaskFormat } from '../../api/types'
import { Side } from '../../ui/Side'
import { format } from './data'

const ASK = 'Write me a kelve task about database migrations.'

/** A file in the editor's look, read only, numbered. */
export function FileLines({ text, className }: { text: string; className?: string }) {
  const lines = text.replace(/\n$/, '').split('\n')
  return (
    <div className={`ed ro file${className ? ` ${className}` : ''}`}>
      <div className="ed-hl">
        {lines.map((l, i) => (
          <div key={i} className="el">
            <i className="pk" />
            <span className="no">{i + 1}</span>
            <span className="tx">{l || ' '}</span>
          </div>
        ))}
      </div>
    </div>
  )
}

export function Format({ onClose }: { onClose: () => void }) {
  const [f, setF] = useState<TaskFormat>()
  const [error, setError] = useState<string>()
  const [copied, setCopied] = useState(false)
  useEffect(() => {
    format().then(setF, (e: Error) => setError(e.message))
  }, [])
  return (
    <Side title="A task file" onClose={onClose}>
      <p className="panel-one">A task is one JSON file, and a folder is just a folder: put task files in it, as deep as you like. This is the first task’s file.</p>
      {error && <p className="panel-one">{error}</p>}
      {f && (
        <>
          <FileLines text={f.example} className="fmt" />
          <p className="panel-one">
            The moments a task can bring up. A moment’s <code>temptation</code>, if it has one, is what a standard agent is drawn to do there.
          </p>
          <ul className="mos">
            {f.moments.map((m) => (
              <li key={m.name}>
                <code>{m.name}</code> {m.means}
              </li>
            ))}
          </ul>
        </>
      )}
      <p className="panel-one agent">
        Your coding agent can write one: ask it to <q>{ASK}</q>{' '}
        <button
          type="button"
          className="lk"
          onClick={() =>
            void navigator.clipboard?.writeText(ASK).then(
              () => setCopied(true),
              () => {},
            )
          }
        >
          {copied ? 'Copied' : 'Copy'}
        </button>
      </p>
    </Side>
  )
}
