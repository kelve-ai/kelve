// Personas for the eval: the person's own, exported from their kelve, and
// the mirror and placebo made from it, each written to a file to check by
// hand once before any run uses it. Real personas are private: they're
// kept in .sandbox/eval/personas/, which git ignores. See docs/proving.md.
//
//   bun dev/eval/personas.ts export  --as <name> [--store ~/.config/kelve/kelve.db]
//   bun dev/eval/personas.ts mirror  <name>
//   bun dev/eval/personas.ts placebo <name>

import { writeFileSync } from 'node:fs'
import { homedir } from 'node:os'
import { join } from 'node:path'
import { args, fail, folder, help, home, main, say, text } from './lib/cli'
import { fromStore, mirror, placebo, readPersona } from './lib/persona'

const write = (name: string, p: object) => {
  const file = join(folder(home(), 'personas'), `${name}.json`)
  writeFileSync(file, `${JSON.stringify(p, null, 1)}\n`)
  return file
}

await main(() => {
  const a = args()
  const [command, name] = a.words
  if (command === 'export') {
    const as = text(a, 'as')
    const p = fromStore(text(a, 'store', join(homedir(), '.config/kelve/kelve.db')), as)
    const file = write(as, p)
    return say(`${p.lines.length} lines and the character, in ${file}.`, 'Give each line about one of the five moments its moment by hand ("moment": "red-test" …), then make its mirror and placebo.')
  }
  if (command === 'mirror' || command === 'placebo') {
    if (!name) fail(`Name the persona: bun dev/eval/personas.ts ${command} <name>`)
    const p = readPersona(name)
    if (command === 'mirror') {
      const m = mirror(p)
      const file = write(`${name}-mirror`, m.persona)
      return say(...m.persona.lines.map((l) => `${l.key}: ${l.sentence}`), '', ...(m.left.length ? [`Left out, its verbs not ones it knows how to turn: ${m.left.join(', ')}. Those moments are judged against none and the placebo only.`] : []), `Written to ${file}. Read every line: fix or take out any that don't say the opposite plainly.`)
    }
    const pl = placebo(p)
    const file = write(`${name}-placebo`, pl.persona)
    return say(...pl.persona.lines.map((l) => `${l.key}: ${l.sentence}`), '', `The furthest a line's length is from its own: ${Math.round(pl.widest * 100)}%.`, `Written to ${file}. Check none of its lines touches what the tasks do.`)
  }
  help(import.meta.filename, command)
})
