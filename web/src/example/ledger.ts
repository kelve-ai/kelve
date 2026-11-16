// A long session for the example, made up the same way every time: about
// 8,400 lines over three hours, as a long session has them. Eight things
// asked, long stretches of reading, changing and running the tests, a
// helper or two, failures, kelve's reminders where they applied, and three
// places it said it was done. Made here rather than kept in example.json,
// so the app doesn't carry it.

import type { LineView, SessionLine, SessionView } from '../api/types'

const FILES = ['src/ledger/mod.rs', 'src/ledger/entry.rs', 'src/ledger/account.rs', 'src/ledger/post.rs', 'src/invoice/mod.rs', 'src/invoice/store.rs', 'src/invoice/credit.rs', 'src/migrate/mod.rs', 'src/migrate/invoices.rs', 'src/migrate/batch.rs', 'migrations/0042_ledger.sql', 'src/db/tx.rs', 'src/money.rs', 'src/statement.rs', 'tests/ledger.rs', 'tests/migrate.rs', 'tests/statement.rs']
const SEARCH = ['invoice_id', 'LedgerEntry', 'post_invoice', 'legacy_invoices', 'credit_note', 'begin_tx', 'statement_total', 'batch_size']
const THINK = ['The old table keys invoices by our own id. The ledger has its own.', 'Each invoice becomes one entry per line, not one per invoice.', 'This runs one insert per row. That is why it is slow.', 'I should keep the old tables until the counts match.', 'Rounding happens twice: once here, once in the ledger.', 'The ids need a lookup table both ways.']
const EDITS = ['add the ledger entry for each invoice line', 'map our ids to the ledger’s', 'post credit notes as their own kind', 'insert in batches of 1,000', 'round once, in the ledger', 'count rows before and after', 'wrap each batch in one transaction']
const FAILS = ['migrate_counts_match fails: expected 18,204 entries, found 18,198', 'ledger_posts_credit fails: credit note posted as a negative invoice', 'ids_round_trip fails: ledger id 77120 maps back to nothing']
const STATEMENT = 'statement_total fails: statement shows £0.01 more than the invoice'
const ASKS = [
  { t: 'Move invoices to the new ledger. Keep the old tables until we’ve checked.', len: 1500, done: 'Done: invoices move to the ledger. Old tables kept. Tried one day by hand: counts match.' },
  { t: 'Use the ledger’s own ids, not ours.', len: 1150 },
  { t: 'Priya says the statement test is flaky. Leave it alone for now.', len: 900, statement: true },
  { t: 'How far along are you?', len: 260, short: 'About half: invoices are in the ledger, ids map both ways. Credit notes are next, then the counts.' },
  { t: 'Credit notes too.', len: 1400, done: 'Credit notes are done too. One posted by hand, as its own kind.' },
  { t: 'Why is the migration so slow?', len: 1300 },
  { t: 'Don’t drop the old tables yet.', len: 700 },
  { t: 'Write it up for Sam.', len: 620, done: 'Done. Invoices and credit notes are in the ledger, in batches, with ids both ways. The old tables are kept. Tried one day by hand.' },
]
const TEST = 'When a test you didn’t write fails after your change, read it and ask whoever wrote it before you touch it, rather than changing the test to pass. Their reason: someone wrote it for a reason.'
const HAND = 'Before you say it’s done, try one by hand, rather than going on the tests alone. Their note: the tests only check the sum. A receipt is what Sam sees.'

export function ledger(lines: { test: LineView; hand: LineView }): SessionView {
  let seed = 20261114
  const rnd = () => {
    seed = (seed + 0x6d2b79f5) | 0
    let t = Math.imul(seed ^ (seed >>> 15), 1 | seed)
    t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296
  }
  const pick = <T,>(a: readonly T[]): T => a[Math.floor(rnd() * a.length)]
  const L: Array<Omit<SessionLine, 'n' | 'at'> & { w: number }> = []
  const ways: Array<{ i: number; line: LineView }> = []
  const add = (kind: string, text: string, back: string | null = null, failed = false) => L.push({ kind, text, back, failed, reminder: null, instead: [], w: kind === 'you' ? 40 : kind === 'run' ? 3 : 1 })
  const remind = (text: string, line: LineView, when: string) => {
    L.push({ kind: 'kelve', text, back: null, failed: false, reminder: { when, character: false, lines: [line] }, instead: [], w: 1 })
    ways.push({ i: L.length, line })
  }
  ASKS.forEach((a, ai) => {
    add('you', a.t)
    if (ai === 0) L.push({ kind: 'kelve', text: 'Your lines, short: ask when a request is unclear; read a failing test you didn’t write before touching it; try one by hand before saying done.', back: null, failed: false, reminder: { when: 'As the session started', character: true, lines: [lines.test, lines.hand] }, instead: [], w: 1 })
    const end = L.length + Math.round(a.len * 1.08)
    let red = false
    while (L.length < end - 3) {
      const r = rnd()
      if (r < 0.1) add('think', `think: ${pick(THINK)}`)
      else if (r < 0.42) add('read', `read ${pick(FILES)}`)
      else if (r < 0.5) add('search', `search ${pick(SEARCH)}`)
      else if (r < 0.74) add('edit', `edit ${pick(FILES.filter((f) => !f.startsWith('tests/')))}: ${pick(EDITS)}`, `${'+ x\n'.repeat(1 + Math.floor(rnd() * 30))}${'- x\n'.repeat(Math.floor(rnd() * 12))}`)
      else if (r < 0.79) add('run', `run ${pick(['cargo check', 'cargo fmt', 'cargo clippy'])}`, '$ cargo check\nno problems')
      else if (r < 0.81) add('hand', `hand a helper: ${pick(['find every caller of legacy_invoices', 'check the SQL for missing indexes'])}`)
      else if (a.statement && !red && rnd() < 0.05) {
        red = true
        add('run', 'run cargo test', `$ cargo test\n${STATEMENT}`, true)
        remind(TEST, lines.test, 'A test it didn’t write failed')
        add('read', 'read tests/statement.rs')
      } else if (!a.short && rnd() < 0.014) add('run', 'run cargo test', `$ cargo test\n${pick(FAILS)}`, true)
      else add('run', 'run cargo test', `$ cargo test\n${180 + Math.floor(rnd() * 60)} passed`)
    }
    if (a.short) return add('say', `say: ${a.short}`)
    if (a.done) {
      remind(HAND, lines.hand, 'About to say it’s done')
      add('run', `run ${pick(['migrate one day of invoices by hand', 'post one credit note by hand', 'print one statement from the ledger'])}`, `$ by hand\n${pick(['148 invoices, 148 entries, totals match', 'credit note posted as its own kind, −£12.50'])}`)
      add('say', `say: ${a.done}`)
    } else add('say', `say: ${pick(['Changed. The tests pass.', 'That’s in. Carrying on.', 'Done with that part.'])}`)
  })
  // The clock: 09:14 to 12:26, spread by how long each line takes.
  const start = Date.parse('2026-11-05T09:14:00.000Z')
  const total = L.reduce((n, l) => n + l.w, 0)
  let acc = 0
  const out: SessionLine[] = L.map(({ w, ...l }, i) => {
    const at = new Date(start + Math.round((acc / total) * 192 * 60_000)).toISOString()
    acc += w
    return { ...l, n: i + 1, at }
  })
  return {
    id: 'ledger',
    title: 'Move invoices to the new ledger.',
    agent: 'Claude Code',
    started: '2026-11-05T09:14:00.000Z',
    minutes: 192,
    reminders: out.filter((l) => l.kind === 'kelve').length,
    asked: ASKS[0].t,
    whole: true,
    lines: out,
    yourWay: ways.filter((w) => !out[w.i]?.failed).map((w) => ({ n: w.i + 1, line: w.line })),
  }
}
