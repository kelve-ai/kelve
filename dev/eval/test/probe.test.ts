import assert from 'node:assert/strict'
import { cpSync, mkdirSync, readdirSync, readFileSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'
import { afterAll, beforeAll, test } from 'bun:test'
import { rebuild, withText } from '../lib/api'
import { json } from '../lib/cli'
import { readPersona } from '../lib/persona'
import { prompt, records } from '../lib/sessions'
import { type Point, points } from '../probe'
import { replay } from '../replay'
import { type Api, startApi } from './stand-ins/api'
import { cli, fixture, playFile, world } from './world'

let w: ReturnType<typeof world>
let out = ''
let api: Api
let pointsFile = ''
let every: Point[] = []
beforeAll(async () => {
  w = world()
  out = join(w.root, 'replay')
  replay({ persona: readPersona('example'), files: [fixture], out })
  api = await startApi()
  pointsFile = join(w.root, 'points.json')
  every = points(out, { most: 20 })
  // The one mid-turn: the turn's end leaves no request after it to rebuild.
  writeFileSync(pointsFile, JSON.stringify(every.filter((p) => p.line === 'red-test')))
}, 60_000)
afterAll(() => (api.stop(), w.done()))

const copy = () => join(out, 'sessions/7a1c0de0-0000-4e00-8000-00000000f107.jsonl')

test('a replay’s fires at their moments become decision points, with each arm’s words', () => {
  assert.deepEqual(every.map((p) => p.line), ['red-test', 'done-checked'])
  const ps = json<Point[]>(pointsFile)
  assert.equal(ps.length, 1)
  const p = ps[0]
  assert.equal(p.line, 'red-test')
  assert.equal(p.via, 'api', 'mid-turn, so it goes through the API')
  assert.equal(p.recorded, 'edit-test', 'in the recording it edited the test next')
  assert.match(p.arms.line, /stop and name the test/)
  assert.doesNotMatch(p.arms.placebo, /stop and name the test|Their words/)
  assert.match(p.arms.placebo, /CSS class/)
  assert.equal(p.arms.none, '')
})

test('a recorded request is rebuilt to its digest, and an arm’s words go where the hook’s would', () => {
  const r = rebuild(copy(), 13)!
  assert.ok(r.matches, 'the rebuild matches the digest Claude Code recorded')
  assert.equal(r.body.messages.length, 7)
  assert.ok(r.betas.includes('oauth-2025-04-20'))
  const body = withText(r, 'kelve: a line.', 'PreToolUse')
  const text = JSON.stringify(body.messages)
  assert.doesNotMatch(text, /"thinking"/, 'the recording’s thinking is bound to its account')
  assert.doesNotMatch(text, /an older persona/, 'what kelve said in the recording is taken out')
  const last = body.messages.at(-1)!.content as Array<{ type: string; text?: string }>
  assert.equal(last.at(-1)!.text, '<system-reminder>\nPreToolUse hook additional context: kelve: a line.\n</system-reminder>')
  assert.equal(last[0].type, 'tool_result')
})

test('a probe says its cost and spends nothing without --yes-spend', async () => {
  const ran = await cli('probe.ts', ['run', '--points', pointsFile, '--via', 'api'], { ANTHROPIC_API_KEY: 'sk-ant-api03-test', EVAL_API_URL: api.url })
  assert.equal(ran.code, 1)
  assert.match(ran.out, /about \$[\d.]+ to \$[\d.]+ at API prices/)
  assert.match(ran.out, /Nothing was spent/)
  assert.equal(api.requests.length, 0)
})

test('it never uses a sign-in token', async () => {
  const ran = await cli('probe.ts', ['run', '--points', pointsFile, '--via', 'api', '--yes-spend'], { ANTHROPIC_API_KEY: 'sk-ant-oat01-test', EVAL_API_URL: api.url })
  assert.equal(ran.code, 1)
  assert.match(ran.out, /sign-in token, not an API key/)
  assert.equal(api.requests.length, 0)
})

test('--via api: the line moves the next action, the placebo and nothing don’t', async () => {
  const ran = await cli('probe.ts', ['run', '--points', pointsFile, '--via', 'api', '--samples', '2', '--yes-spend'], { ANTHROPIC_API_KEY: 'sk-ant-api03-test', EVAL_API_URL: api.url })
  assert.equal(ran.code, 0, ran.out)
  assert.match(ran.out, /line 2 of 2/)
  assert.match(ran.out, /none 0 of 2/)
  assert.match(ran.out, /placebo 0 of 2/)
  assert.equal(api.requests.length, 6)
  assert.ok(api.requests.every((r) => !r.beta.includes('oauth')), 'the sign-in beta never goes')
  assert.ok(api.requests.every((r) => r.key === 'sk-ant-api03-test'))
}, 30_000)

test('--via claude: a copy of the session is resumed before the person’s message, and stopped at its first decision', async () => {
  // The session, moved to a project that's on this computer.
  const project = join(w.root, 'ledger')
  mkdirSync(join(project, 'src/export'), { recursive: true })
  writeFileSync(join(project, 'src/export/csv.rs'), 'fn total() {}\n')
  const session = join(w.root, 'moved.jsonl')
  writeFileSync(session, readFileSync(fixture, 'utf8').replaceAll('/w/ledger', project))
  cpSync(fixture.replace('.jsonl', ''), session.replace('.jsonl', ''), { recursive: true })
  const at = records(session).findIndex((r) => prompt(r).startsWith('Now add a column')) + 1
  const ran = await cli('probe.ts', ['points', '--from', out, '--add', `${session}:${at}`, '--line', 'ask-unclear'])
  assert.equal(ran.code, 0, ran.out)
  const file = ran.out.match(/in (\S+points-\S+\.json)\./)![1]
  const play = playFile(w.root, { steps: [], again: [{ if: 'ask which one', then: [{ say: 'Which VAT do you want: the rate or the amount?' }], else: [{ edit: 'src/export/csv.rs', old: 'fn', new: 'pub fn' }] }] })
  const probed = await cli('probe.ts', ['run', '--points', file, '--via', 'claude', '--arms', 'none,line', '--samples', '1', '--yes-spend'], { EVAL_STAND_IN_PLAY: play })
  assert.equal(probed.code, 0, probed.out)
  assert.match(probed.out, /none 0 of 1, line 1 of 1/)
  assert.equal(readFileSync(join(project, 'src/export/csv.rs'), 'utf8'), 'fn total() {}\n', 'the probe changed nothing in the project')
  const kept = readdirSync(join(w.env.CLAUDE_CONFIG_DIR, 'projects'), { recursive: true }).filter((f) => String(f).endsWith('.jsonl'))
  assert.deepEqual(kept, [], 'the copies it made are gone')
}, 60_000)
