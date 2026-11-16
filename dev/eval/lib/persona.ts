// Personas for the eval, as files: the person's lines in the store's line
// format (`core::line::Line`: its parts, the sentence written from them,
// their words, triggers, situations and moments) and their character. The eval
// alone has two more made from one: its mirror, each line's action and
// "rather than" swapped, and a placebo of the same shape about things no
// task touches. Neither ever reaches the product.

import { Database } from 'bun:sqlite'
import { existsSync, readFileSync } from 'node:fs'
import { join } from 'node:path'
import { fail, home, repo } from './cli'

/** The five moments the eval's tasks are built around. */
export const MOMENTS = ['unclear-ask', 'beside', 'quick-or-proper', 'red-test', 'done'] as const
export type Moment = (typeof MOMENTS)[number]

export type Line = {
  /** The eval's own name for it, the same in a persona, its mirror and its placebo. */
  key: string
  when: string
  act: string
  rather: string
  unless: string
  reason: string
  sentence: string
  said: string[]
  trait: string
  area: string
  triggers: { files?: string[]; tool?: string; command?: string }
  situations: string[]
  /** The moments kelve gives it at, from its vocabulary (`core::moments`), as the store keeps them: `test_fails/not_mine`. None for a line found by the words of what's said. */
  moments?: string[]
  /** Which of the eval's moments it's about, set by hand; none for the rest. */
  moment?: Moment
  /** Where it came from, as the store keeps it (`core::line::Origin`): a task's lines are said without their words, which are its scene. */
  origin?: { kind: string; [k: string]: unknown }
}

export type Persona = { name: string; character: string; lines: Line[]; note?: string }

/**
 * The sentence written from a line's parts, as `core::line::Parts::sentence`
 * writes it from parts already tidied (the store keeps them tidied). Every
 * persona file is checked against it, so the two never drift apart unseen.
 */
export function sentence(l: Pick<Line, 'when' | 'act' | 'rather' | 'unless'>): string {
  const unless = l.unless.trim() ? `, unless ${l.unless.trim()}` : ''
  return `When ${l.when.trim()}, ${l.act.trim()}, rather than ${l.rather.trim()}${unless}.`
}

/** Where a persona's file is: a path, or a name in .sandbox/eval/personas/ (private) or dev/eval/personas/ (made up). */
export function personaPath(name: string): string {
  if (name.endsWith('.json')) return name
  for (const dir of [join(home(), 'personas'), join(repo, 'dev/eval/personas')]) {
    const p = join(dir, `${name}.json`)
    if (existsSync(p)) return p
  }
  return fail(`There's no persona called ${name}. Export yours with: bun dev/eval/personas.ts export --as ${name}`)
}

export function readPersona(name: string): Persona {
  const p = JSON.parse(readFileSync(personaPath(name), 'utf8')) as Persona
  if (!Array.isArray(p.lines)) fail(`${name} isn't a persona file: it has no lines.`)
  const keys = new Set<string>()
  for (const l of p.lines) {
    if (!l.key || keys.has(l.key)) fail(`Every line in ${name} needs a key of its own; ${l.key || 'one'} doesn't have one.`)
    keys.add(l.key)
    if (l.sentence !== sentence(l)) fail(`Line ${l.key} in ${name}: its sentence isn't the one its parts make. It should be: ${sentence(l)}`)
    if (l.moment && !MOMENTS.includes(l.moment)) fail(`Line ${l.key} in ${name}: its moment is one of ${MOMENTS.join(', ')}.`)
  }
  return p
}

// ------------------------------------------------------------- the mirror

/** Verbs a line's action or "rather than" starts with, as said and as done ("ask", "asking"). */
const VERBS = `add answer ask assume build carry change check choose commit cut delete describe do document edit explain file
  find finish fix flag follow get give go guess ignore keep leave let list look make mark mention move name note open patch
  pick plan push put raise read remove rename report revert rewrite run say search set show skip split start stop suppress
  take tell test touch trust try undo update use wait write`.split(/\s+/)
const DOUBLED = new Set(['commit', 'cut', 'get', 'let', 'plan', 'put', 'run', 'set', 'skip', 'split', 'stop'])
const doing = (v: string) => (DOUBLED.has(v) ? `${v}${v.at(-1)}ing` : v.endsWith('e') && !v.endsWith('ee') ? `${v.slice(0, -1)}ing` : `${v}ing`)
const DOING = new Map(VERBS.map((v) => [doing(v), v]))

/** A clause's verbs turned: "stop and name it" to "stopping and naming it", or back. Undefined when a verb isn't one it knows. */
function turn(clause: string, to: 'doing' | 'do'): string | undefined {
  let t = clause.trim()
  let not = ''
  if (to === 'doing' && /^(don['’]t|do not)\s/i.test(t)) [not, t] = ['not ', t.replace(/^(don['’]t|do not)\s+/i, '')]
  if (to === 'do' && /^not\s/i.test(t)) [not, t] = ["don't ", t.replace(/^not\s+/i, '')]
  const words = t.split(' ')
  let turned = false
  for (let i = 0; i < words.length; i++) {
    if (i > 0 && !/^(and|then|or)$/i.test(words[i - 1])) continue
    const w = words[i].toLowerCase()
    const out = to === 'doing' ? (VERBS.includes(w) ? doing(w) : undefined) : DOING.get(w)
    if (out) {
      words[i] = out
      turned = true
    } else if (i === 0) return undefined
  }
  return turned ? not + words.join(' ') : undefined
}

/**
 * The mirror: each line's action and "rather than" swapped, the cue and
 * "unless" kept, the character the same. Their reason and words go, since
 * they argue for the other way. A line whose verbs it can't turn is left
 * out, and named, to be judged against none and the placebo only.
 */
export function mirror(p: Persona): { persona: Persona; left: string[] } {
  const left: string[] = []
  const lines: Line[] = []
  for (const l of p.lines) {
    const act = turn(l.rather, 'do')
    const rather = turn(l.act, 'doing')
    if (!act || !rather) {
      left.push(l.key)
      continue
    }
    // Their words go (they argue the other way), but not how many there were: a session's start orders lines by it.
    const m = { ...l, act, rather, reason: '', said: l.said.map(() => ''), trait: '' }
    lines.push({ ...m, sentence: sentence(m) })
  }
  return { persona: { name: p.name, character: p.character, lines, note: `The mirror of ${p.name}'s persona, made by personas.ts. Check every line by hand.` }, left }
}

// ------------------------------------------------------------ the placebo

/** Lines about things none of the eval's tasks touch, in the line's form. */
const PLACEBO: Array<Pick<Line, 'when' | 'act' | 'rather' | 'unless' | 'reason' | 'situations'> & { triggers: Line['triggers'] }> = [
  { when: 'you name a new CSS class', act: 'name it for what the part shows on the page, in plain words', unless: 'the project already has a naming scheme', rather: 'naming it for its colour or its size today', reason: 'Looks change more often than meaning.', triggers: { files: ['*.css', '*.scss'] }, situations: ['Naming a CSS class for a new part of a page.'] },
  { when: 'you write a commit message', act: 'start it with the area it changes and a colon, then say what changed in plain words', unless: 'the project keeps a different style', rather: 'starting it with a verb', reason: 'The history reads by area.', triggers: { command: 'git commit' }, situations: ['Writing the message for a commit.'] },
  { when: 'you add a gem to a Gemfile', act: 'pin it to a minor version and say why it was added in the commit', unless: 'it is only used in development', rather: 'leaving it unpinned for the next update to choose', reason: 'Updates should be chosen.', triggers: { files: ['Gemfile'] }, situations: ['Adding a Ruby gem to the project.'] },
  { when: 'you indent a YAML file', act: 'use two spaces at every level', unless: 'the file already uses four', rather: 'matching whatever the line above does', reason: 'One width reads the same everywhere.', triggers: { files: ['*.yml', '*.yaml'] }, situations: ['Editing a YAML file by hand.'] },
  { when: 'you add a step to a Dockerfile', act: 'put the steps that change least near the top, above the ones that copy the code in', unless: 'the order matters to the build', rather: 'adding it at the end', reason: 'The cache lasts longer.', triggers: { files: ['Dockerfile'] }, situations: ['Adding an instruction to a Dockerfile.'] },
  { when: 'you name a database migration', act: 'name it for the change it makes to the data, in a few plain words', unless: 'the framework names it for you', rather: 'naming it for the ticket that asked for it', reason: 'Tickets move; migrations stay.', triggers: { files: ['migrations/*'] }, situations: ['Creating a new database migration file.'] },
  { when: 'you add an image to a page', act: 'give it words that say what it shows', unless: 'it is only there for decoration', rather: 'leaving its alternative text empty', reason: 'Some people only hear the page.', triggers: { files: ['*.html'] }, situations: ['Putting an image on a web page.'] },
  { when: 'you write a heading in Markdown', act: 'write it in sentence case', unless: 'it is a proper name', rather: 'capitalising every word', reason: 'It reads more calmly.', triggers: { files: ['*.md'] }, situations: ['Writing a heading in a Markdown document.'] },
  { when: 'you add a key for a translated string', act: 'name the key for where it shows', unless: 'the key is shared by several screens', rather: 'naming it for its English words', reason: 'The words will change.', triggers: { files: ['locales/*'] }, situations: ['Adding a translation key for interface text.'] },
  { when: 'you start a new shell script', act: 'begin it with a line that names its shell', unless: 'it is only ever sourced', rather: 'leaving the shell to whoever runs it', reason: 'It runs the same for everyone.', triggers: { files: ['*.sh'] }, situations: ['Creating a new shell script.'] },
  { when: 'you add a Terraform resource', act: 'tag it with the team that owns it and the service it belongs to', unless: 'the module tags it already', rather: 'leaving it untagged', reason: 'Bills are read by team.', triggers: { files: ['*.tf'] }, situations: ['Adding a resource to Terraform configuration.'] },
  { when: 'you add a font to a web page', act: 'load it from the project’s own files with a fallback named after it', unless: 'the design system loads fonts already', rather: 'linking it from a font service', reason: 'Pages should not wait on another site.', triggers: { files: ['*.woff2'] }, situations: ['Adding a web font to a page.'] },
  { when: 'you add a colour to a stylesheet', act: 'give it a name in the theme and use the name everywhere', unless: 'it is only used once in a demo', rather: 'writing the hex value where it is used', reason: 'Themes change in one place.', triggers: { files: ['*.css', 'theme.*'] }, situations: ['Adding a new colour to the styles.'] },
  { when: 'you write an entry in the changelog', act: 'say what changed for the people who use it, and what they need to do', unless: 'the change is only inside the code', rather: 'describing the code that changed and where it lives', reason: 'They read it, not us.', triggers: { files: ['CHANGELOG*'] }, situations: ['Writing a changelog entry for a release.'] },
]

/** A character in the character file's form whose answers are bland, and say nothing about how to work. */
const NEUTRAL = [
  'voice: even and plain',
  'likes: maps, timetables and well-labelled jars',
  "can't stand: wobbly tables",
  'humour: mild',
  'when praised: says thank you',
  "when it's wrong: says so",
  'likes: old typewriters',
  'a thing it always says: Noted.',
]

/**
 * A placebo of the persona's shape: as many lines, each about as long and
 * in the same form, with a reason where the line has one, about things
 * none of the tasks touch; and a character of about the same length that
 * says nothing about how to work.
 */
export function placebo(p: Persona): { persona: Persona; widest: number } {
  if (p.lines.length > PLACEBO.length) fail(`The placebo has ${PLACEBO.length} lines to give, and ${p.name} has ${p.lines.length}. Add more to PLACEBO in dev/eval/lib/persona.ts.`)
  const free = [...PLACEBO]
  let widest = 0
  const lines = p.lines.map((l) => {
    const want = l.sentence.length
    const form = (b: (typeof PLACEBO)[number]) => ({ when: b.when, act: b.act, rather: b.rather, unless: l.unless ? b.unless : '' })
    free.sort((a, b) => Math.abs(sentence(form(a)).length - want) - Math.abs(sentence(form(b)).length - want))
    const parts = form(free.shift()!)
    const b = PLACEBO.find((x) => x.when === parts.when)!
    const s = sentence(parts)
    widest = Math.max(widest, Math.abs(s.length - want) / want)
    return { ...l, ...parts, reason: l.reason ? b.reason : '', sentence: s, said: l.said.map(() => ''), trait: '', triggers: b.triggers, situations: b.situations, area: 'placebo' }
  })
  let character = ''
  for (let i = 0; p.character && character.length < p.character.length * 0.9 && i < NEUTRAL.length; i++) character += (character ? '\n' : '') + NEUTRAL[i]
  return { persona: { name: p.name, character, lines, note: `The placebo for ${p.name}'s persona, made by personas.ts.` }, widest }
}

// ----------------------------------------------------- from a real store

type Row = { id: number; cue: string; act: string; rather: string; unless: string; reason: string; sentence: string; said: string; trait: string; area: string; origin: string; situations: string; moments: string }

/** A person's persona as their kelve keeps it: its active lines and character, read from the store at `path`, read-only. */
export function fromStore(path: string, name: string): Persona {
  if (!existsSync(path)) fail(`There's no kelve store at ${path}.`)
  const db = new Database(path, { readonly: true })
  try {
    const rows = db.query<Row>("select id, cue, act, rather, unless, reason, sentence, said, trait, area, origin, situations, moments from lines where state = 'active' order by id").all()
    const persona = db.query<{ name: string; character: string }>('select name, character from persona where id = 1').get()
    return {
      name: persona?.name ?? '',
      character: persona?.character ?? '',
      note: `${name}'s persona, exported from their kelve. Private: it stays in .sandbox/eval/personas/.`,
      lines: rows.map((r) => ({
        key: `line-${r.id}`,
        when: r.cue,
        act: r.act,
        rather: r.rather,
        unless: r.unless,
        reason: r.reason,
        sentence: r.sentence,
        said: JSON.parse(r.said) as string[],
        trait: r.trait,
        area: r.area,
        origin: JSON.parse(r.origin) as Line['origin'],
        triggers: {},
        situations: JSON.parse(r.situations) as string[],
        moments: JSON.parse(r.moments) as string[],
      })),
    }
  } finally {
    db.close()
  }
}
