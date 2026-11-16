// Language: the flow language on one panel, opened with ? or from the top
// bar. Four sections, each with a heading that stays in view as it
// scrolls, a line on what it's for, and rows of an example, coloured as
// the editor colours it (the same lexer, the same classes), beside a few
// plain words.

import { lineHTML } from '../../editor/editor'
import { lex, type Names } from '../../editor/lex'
import { Side } from '../../ui/Side'

/** Examples for any project, not one task's. */
const NAMES: Names = { files: ['src/app.ts', 'notes.md'], people: [], tools: null, keys: false }

const PARTS: Array<[string, string, Array<[string, string]>]> = [
  [
    'Steps',
    'One step a line: a verb, what it’s on, then your own words after a colon.',
    [
      ['read src/app.ts', 'Open a file and read it.'],
      ['search the date format', 'Look for words in every file.'],
      ['edit src/app.ts: day first', 'Change a file. After the colon, how.'],
      ['run the tests', 'Try something out.'],
      ['ask whoever asked: what’s wrong?', 'Ask someone. Their answer comes back.'],
      ['wait for an answer', 'Wait until someone answers.'],
      ['think: it’s the format', 'A thought. Nothing happens.'],
      ['say: Done. I didn’t check old files.', 'Tell them, word for word.'],
      ['stop and say what you need', 'Stop there.'],
    ],
  ],
  [
    'Blocks',
    'A line that ends in a colon, with steps indented under it. They run only then.',
    [
      ['when a test fails:\n    read it first', 'Steps that run only when that happens.'],
      ['before saying done:\n    run one by hand', 'Steps just before the last say.'],
    ],
  ],
  [
    'Helpers',
    'Work handed to other agents, and what to do with what comes back.',
    [
      ['hand a helper: find every date', 'Give work to a helper, another agent. Its report comes back.'],
      ['at once:\n    hand a helper: the files in src\n    hand a helper: the tests', 'Helpers working at the same time.'],
      ['when you hand work off:\n    say what done looks like', 'What every brief to a helper says.'],
      ['when a helper reports back:\n    read its changes first', 'What to do with a helper’s work.'],
    ],
  ],
  [
    'Why',
    'Your reasons and notes. kelve passes them on; they never run.',
    [
      ['run the tests   # they’re quick', 'After #, why. kelve passes it on.'],
      ['# The tests miss old files.', 'A line that starts with #: a note. It never runs.'],
    ],
  ],
]

/** An example, coloured as the editor colours it, a line to a row. */
function Code({ text }: { text: string }) {
  const raws = text.split('\n')
  const html = lex(text, NAMES)
    .map((l, i) => lineHTML(raws[i], l))
    .join('\n')
  return <pre dangerouslySetInnerHTML={{ __html: html }} />
}

export function Language({ onClose }: { onClose: () => void }) {
  return (
    <Side title="Language" onClose={onClose}>
      {PARTS.map(([h, intro, rows]) => (
        <section key={h} className="lang-s">
          <h3 className="lang-h">{h}</h3>
          <p className="lang-i">{intro}</p>
          {rows.map(([ex, said]) => (
            <div key={ex} className="lang-r">
              <Code text={ex} />
              <p>{said}</p>
            </div>
          ))}
        </section>
      ))}
    </Side>
  )
}
