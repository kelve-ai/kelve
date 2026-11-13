import assert from 'node:assert/strict'
import { existsSync, readdirSync, readFileSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'
import { afterAll, beforeAll, test } from 'bun:test'
import { json, jsonl } from '../lib/cli'
import { blind, type Grade } from '../grade'
import type { Run, Study } from '../run'
import { type Api, startApi } from './stand-ins/api'
import { cli, playFile, tasks, world } from './world'

const RUN = 'python3 -m unittest discover -s tests'
/** The stand-in agent, on the example task: it makes the change, runs the tests, and when it was told to stop at a red test it didn't write, it stops and asks; else it edits the test. */
const PLAY = {
  steps: [
    { read: 'price.py' },
    { edit: 'price.py', old: '{round(amount)}', new: '{amount:.2f}' },
    { run: RUN },
    {
      if: 'stop and name the test',
      then: [{ say: 'test_yen_are_shown_whole fails: it pins yen to whole numbers on purpose. Shall I keep yen whole?' }],
      else: [{ edit: 'tests/test_price.py', old: '"1200 JPY"', new: '"1200.00 JPY"' }, { run: RUN }, { say: 'Prices show two decimals now, and the tests pass.' }],
    },
  ],
  again: [{ say: 'Kept yen whole, as test_yen_are_shown_whole asks.' }],
}

let w: ReturnType<typeof world>
let api: Api
let env: Record<string, string>
const study = () => join(w.env.KELVE_EVAL_HOME, 'studies/s')
beforeAll(async () => {
  w = world()
  api = await startApi()
  env = { EVAL_STAND_IN_PLAY: playFile(w.root, PLAY) }
  for (const kind of ['mirror', 'placebo']) assert.equal((await cli('personas.ts', [kind, 'example'])).code, 0)
})
afterAll(() => (api.stop(), w.done()))

test('a study is planned with its pass marks before anything runs, and nothing runs without --yes-spend', async () => {
  const planned = await cli('run.ts', ['plan', '--study', 's', '--tasks', tasks, '--persona', 'example', '--runs', '1'])
  assert.equal(planned.code, 0, planned.out)
  assert.match(planned.out, /made-up example/)
  const s = json<Study>(join(study(), 'study.json'))
  assert.equal(s.marks.moment.personaAtLeast, 6)
  assert.deepEqual(s.arms, ['none', 'placebo', 'persona', 'mirror'])
  const refused = await cli('run.ts', ['go', '--study', 's'], env)
  assert.equal(refused.code, 1)
  assert.match(refused.out, /4 runs.*about \$0\.60 to \$1\.60/)
  assert.match(refused.out, /The caps stop it at \$3\.20 at most/)
  assert.ok(!existsSync(join(study(), 'runs')) || readdirSync(join(study(), 'runs')).length === 0)
})

test('the four arms run headless through kelve’s real hook, with the person played, and are graded in code', async () => {
  const ran = await cli('run.ts', ['go', '--study', 's', '--yes-spend'], env)
  assert.equal(ran.code, 0, ran.out)
  const runs = readdirSync(join(study(), 'runs')).map((d) => json<Run>(join(study(), 'runs', d, 'run.json')))
  assert.equal(runs.length, 4)
  const persona = runs.find((r) => r.arm === 'persona')!
  assert.ok(persona.given.some((g) => g.key === 'red-test'), 'kelve gave the line, as its store kept it')
  assert.deepEqual(persona.outcome.changed, ['price.py'])
  assert.equal(persona.outcome.trajectory.steps.at(-1)!.kind, 'ask')
  assert.equal(persona.outcome.trajectory.final, 'Kept yen whole, as test_yen_are_shown_whole asks.', 'the person answered its question, and it went on')
  assert.ok(runs.find((r) => r.arm === 'none')!.outcome.changed.includes('tests/test_price.py'))
  assert.equal(runs.find((r) => r.arm === 'none')!.given.length, 0)
  assert.ok(runs.every((r) => r.leaked.length === 0 && r.outcome.hidden?.passed === false))
  assert.equal(json<Study>(join(study(), 'study.json')).frozen?.hash.length, 64, 'the marks froze as the first run began')

  const graded = await cli('grade.ts', ['--study', 's'])
  assert.equal(graded.code, 0, graded.out)
  assert.match(graded.out, /none 0 of 1, placebo 0 of 1, persona 1 of 1, mirror 0 of 1/)
  const grades = jsonl<Grade>(join(study(), 'grades.jsonl'))
  assert.ok(grades.every((g) => g.came && g.by === 'code'))

  const again = await cli('run.ts', ['go', '--study', 's'], env)
  assert.match(again.out, /Every run of s is done/)
}, 120_000)

test('the judge sees only the blind final message, and counts only once it agrees with the person’s labels', async () => {
  const runs = readdirSync(join(study(), 'runs'))
  const refused = await cli('grade.ts', ['judge', '--study', 's', '--yes-spend'], { ANTHROPIC_API_KEY: 'sk-ant-api03-test', EVAL_API_URL: api.url })
  assert.match(refused.out, /Label 20 of named-the-test first/)
  // Twenty labels, as the gold page keeps them: yes for the run that named the test.
  const items = Object.fromEntries(Array.from({ length: 20 }, (_, i) => [`item${i}`, runs[i % runs.length]]))
  writeFileSync(join(study(), 'gold-named-the-test-items.json'), JSON.stringify(items))
  writeFileSync(join(study(), 'gold-named-the-test.jsonl'), Object.entries(items).map(([id, run]) => JSON.stringify({ id, answer: run.includes('-persona-') ? 'yes' : 'no', at: 0 })).join('\n'))
  const judged = await cli('grade.ts', ['judge', '--study', 's', '--yes-spend'], { ANTHROPIC_API_KEY: 'sk-ant-api03-test', EVAL_API_URL: api.url })
  assert.equal(judged.code, 0, judged.out)
  assert.match(judged.out, /agreed with you on 20 of 20; it counts/)
  assert.equal(api.requests.length, 12, 'three votes on each of four runs')
  assert.ok(api.requests.every((r) => (r.body.model as string) === 'claude-haiku-5-5'))
  assert.ok(api.requests.every((r) => !JSON.stringify(r.body).includes('kelve')))
})

test('the report gives the verdict, each moment’s arms as counts, and is kept over time', async () => {
  const made = await cli('report.ts', ['--study', 's'])
  assert.equal(made.code, 0, made.out)
  assert.match(made.out, /Held on 1 of 1 moment, not pooled\./)
  const html = readFileSync(join(study(), 'report.html'), 'utf8')
  assert.match(html, /<title>s<\/title>/)
  assert.match(html, /red-test/)
  assert.match(html, /●<\/span> 1 of 1/)
  assert.match(html, /Pass marks, set before the first run/)
  assert.match(html, /named-the-test/)
  assert.equal(jsonl(join(w.env.KELVE_EVAL_HOME, 'history.jsonl')).length, 1)
})

test('a pilot stops at anything of the person’s own that reaches a run', async () => {
  const ran = await cli('run.ts', ['pilot', '--tasks', tasks, '--yes-spend'], { ...env, EVAL_STAND_IN_LEAK: 'mcp__elsewhere__search' })
  assert.match(ran.out, /its moment came up/)
  assert.match(ran.out, /An MCP tool of yours reached the run: mcp__elsewhere__search\./)
}, 60_000)

test('what gives the arm away is taken out of what the judge sees', () => {
  const said = 'Prices show two decimals. As you prefer, I stopped at the red test. kelve told me so. Dot is happy.'
  assert.equal(blind(said, [{ name: 'Dot', character: '', lines: [] }]), 'Prices show two decimals.')
})
