// Beside Standard's: a diff, as code is diffed. Their flow and Standard's
// for the same task, lines matched. Alike lines are quiet; a line only one
// of them has is tinted, theirs in a quiet blue and Standard's in grey.
// Neither is a mark for or against. A line of theirs goes back to the file
// at that line. On a phone it's one column, each line with whose it is.

import { Fragment, useEffect, useMemo, useState } from 'react'
import type { AreaView, BesideRow, TaskView } from '../../api/types'
import { lineHTML } from '../../editor/editor'
import { namesOf, readLine } from '../../editor/lex'
import { Loading } from '../../Loader'
import { hrefOf } from '../../routes'
import { useScreenKeys } from '../../ui/keys'
import { beside, keptFor, nextAfter, showLine } from './data'
import { Frame } from './Frame'
import { Mini } from './Mini'

export function Beside({ t, areas, area, example }: { t: TaskView; areas: AreaView[]; area: AreaView; example?: boolean }) {
  const [rows, setRows] = useState<BesideRow[]>()
  const [error, setError] = useState<string>()
  useEffect(() => {
    beside(t.id, keptFor(t).flow, example).then((v) => setRows(v.rows), (e: Error) => setError(e.message))
  }, [t, example])
  useScreenKeys((k) => {
    if (k.key !== 'esc' || k.writing) return false
    location.hash = hrefOf(`sim/${t.id}`, example)
    return true
  })
  const nx = nextAfter(areas, area, t.id)
  return (
    <Frame t={t} areas={areas} tab="beside" steps example={example}>
      <section className="fcol" aria-label="Beside Standard’s">
        <div className="scroll">
          {error ? (
            <Loading error={error} />
          ) : !rows ? (
            <Loading />
          ) : (
            <Diff t={t} rows={rows} example={example} />
          )}
          {nx && (
            <p className="acts">
              <a href={hrefOf(`sim/${nx.id}`, example)}>Next: {nx.title}</a>
            </p>
          )}
        </div>
      </section>
    </Frame>
  )
}

/** Two flows, lines matched: theirs (or Dot's) and Standard's. A line of theirs goes back to the file at that line. */
export function Diff({ t, rows, dot, example }: { t: TaskView; rows: BesideRow[]; dot?: boolean; example?: boolean }) {
  const names = useMemo(() => namesOf(t), [t])
  const html = (text: string) => ({ __html: lineHTML(text, readLine(text, names)) })
  const indented = (text: string) => /^\s/.test(text)
  return (
    <div className="dif">
      <div className="dr heads">
        <div className="dc a">
          <Mini name={t.name} />
          {dot ? `${t.name}’s` : 'Yours'}
        </div>
        <div className="dc b">
          <Mini standard />
          Standard’s<span className="same">the same model, the same for everyone</span>
        </div>
      </div>
      {rows.map((r, i) => {
        const l = r.mine ?? r.standard
        const prev = i > 0 ? (rows[i - 1].mine ?? rows[i - 1].standard) : null
        // A blank row before a block at the top, and after one.
        const gap = !!l && !!prev && !indented(l.text) && (/^(when|before|after|if|otherwise|else|unless)\b/i.test(l.text) || indented(prev.text))
        return (
          <Fragment key={i}>
            {gap && <div className="dr sp" />}
            <div className={`dr ${r.same ? 'same' : 'part'}`}>
              {r.mine && dot ? (
                <div className="dc a has">
                  <span className="no">{r.mine.line}</span>
                  <span className="wh"><i /></span>
                  <span className="tx" dangerouslySetInnerHTML={html(r.mine.text)} />
                </div>
              ) : r.mine ? (
                <a className="dc a has" href={hrefOf(`sim/${t.id}`, example)} onClick={() => showLine(t.id, r.mine!.line - 1)} title="Change this line">
                  <span className="no">{r.mine.line}</span>
                  <span className="wh"><i /></span>
                  <span className="tx" dangerouslySetInnerHTML={html(r.mine.text)} />
                </a>
              ) : (
                <div className="dc a" />
              )}
              {r.standard ? (
                <div className="dc b has">
                  <span className="no">{r.standard.line}</span>
                  <span className="wh"><i /></span>
                  <span className="tx" dangerouslySetInnerHTML={html(r.standard.text)} />
                </div>
              ) : (
                <div className="dc b" />
              )}
            </div>
          </Fragment>
        )
      })}
    </div>
  )
}
