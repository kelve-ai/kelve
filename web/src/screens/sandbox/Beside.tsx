// Beside Standard Co.'s: a diff, as code is diffed. Their flow and Standard Co.'s
// for the same task, lines matched. Alike lines are quiet; a line only one
// of them has is tinted, theirs in a quiet blue and Standard Co.'s in grey.
// Neither is a mark for or against. A line of theirs goes back to the file
// at that line. On a phone it's one column, each line with whose it is.

import { Fragment, useEffect, useMemo, useRef, useState } from 'react'
import type { AreaView, BesideRow, TaskView } from '../../api/types'
import { lineHTML } from '../../editor/editor'
import { namesOf, readLine } from '../../editor/lex'
import { Loading } from '../../Loader'
import { hrefOf } from '../../routes'
import { useScreenKeys } from '../../ui/keys'
import { beside, keptFor, nextAfter, showLine } from './data'
import { Frame } from './Frame'
import { Mini } from './Mini'
import { called } from '../../words'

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
      <section className="fcol" aria-label="Beside Standard Co.’s">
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

/**
 * Two flows, lines matched: theirs (or Dot's) and Standard Co.'s. A line of
 * theirs goes back to the file at that line. While Dot's is typing itself
 * in, only its first `typed` letters are there, the caret after them.
 */
export function Diff({ t, rows, dot, typed, example }: { t: TaskView; rows: BesideRow[]; dot?: boolean; typed?: number; example?: boolean }) {
  const names = useMemo(() => namesOf(t), [t])
  const html = (text: string) => ({ __html: lineHTML(text, readLine(text, names)) })
  const indented = (text: string) => /^\s/.test(text)
  const caret = useRef<HTMLElement>(null)
  // The line being typed, in view.
  useEffect(() => {
    caret.current?.scrollIntoView({ block: 'nearest' })
  }, [typed])
  /** How many of Dot's letters are left to show, line by line. */
  let left = typed ?? Infinity
  return (
    <div className="dif">
      <div className="dr heads">
        <div className="dc a">
          <Mini name={called(t.name, true)} />
          {dot ? `${called(t.name, true)}’s` : 'Yours'}
        </div>
        <div className="dc b">
          <Mini standard />
          Standard Co.’s<span className="same">the same model, the same for everyone</span>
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
                (() => {
                  const text = r.mine.text
                  const shown = left >= text.length ? text : text.slice(0, Math.max(0, left))
                  const here = left >= 0 && left <= text.length && typed !== undefined
                  const reached = left >= 0
                  left -= text.length + 1
                  return reached ? (
                    <div className="dc a has">
                      <span className="no">{r.mine.line}</span>
                      <span className="wh"><i /></span>
                      <span className="tx">
                        <span dangerouslySetInnerHTML={html(shown)} />
                        {here && <i className="tcaret" ref={caret} />}
                      </span>
                    </div>
                  ) : (
                    <div className="dc a" />
                  )
                })()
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
