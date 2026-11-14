// Over the file of a task that teaches the language: its lessons, one at a
// time. Each says in a sentence or two what to do and why, with the lines
// it means, coloured as the file colours them, to put in with a press, and
// Run, with its key, where a run moves it on. The next comes as the last is
// done, in any wording (`core::world::lessons_shown`); once they're all
// done, it's gone, and the file is theirs.

import { Key } from '../../ui/Key'
import type { LessonView } from '../../api/types'
import { lineHTML } from '../../editor/editor'
import { readLine, type Names } from '../../editor/lex'
import { RUN_KEY } from './Frame'

/** A lesson's words: `code` in them is a flow's, coloured. */
function words(text: string, names: Names) {
  return text.split('`').map((bit, i) => (i % 2 ? <code key={i} dangerouslySetInnerHTML={{ __html: lineHTML(bit, readLine(bit, names)) }} /> : bit))
}

/** Lines as they're shown to put in: what says something, without the indent they all share. */
function dedent(lines: string[]): string[] {
  const said = lines.filter((x) => x.trim())
  const cut = Math.min(...said.map((x) => x.length - x.trimStart().length))
  return said.map((x) => x.slice(cut))
}

export function Guide({ lessons, at, names, put, run, going }: { lessons: LessonView[]; at: number; names: Names; put: (l: LessonView) => void; run: () => void; going: boolean }) {
  const l = lessons[at]
  if (!l) return null
  return (
    <section className="guide" aria-label={`Step ${at + 1} of ${lessons.length}`} key={at}>
      <ol className="gdots" aria-hidden="true">
        {lessons.map((_, i) => (
          <li key={i} className={i < at ? 'done' : i === at ? 'now' : undefined} />
        ))}
      </ol>
      <h2>{l.title}</h2>
      <p>{words(l.text, names)}</p>
      {(l.put || l.run) && (
        <div className="gdo">
          {l.put && (
            <button type="button" className="gput" onMouseDown={(e) => e.preventDefault()} onClick={() => put(l)} aria-label={`Put it in: ${l.put.lines.join(' ').trim()}`}>
              <span className="gcode">
                {dedent(l.put.lines).map((x, i) => (
                    <span key={i} dangerouslySetInnerHTML={{ __html: lineHTML(x, readLine(x, names)) }} />
                  ))}
              </span>
              <span className="gin">Put it in</span>
            </button>
          )}
          {l.run && (
            <button type="button" className={`grun${going ? ' going' : ''}`} onMouseDown={(e) => e.preventDefault()} onClick={run}>
              Run
              <Key k={RUN_KEY} />
            </button>
          )}
        </div>
      )}
    </section>
  )
}
