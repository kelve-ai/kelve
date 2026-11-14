import assert from 'node:assert/strict'
import { test } from 'bun:test'
import { ending } from '../lib/actions'
import { conversation } from '../lib/agent'
import { prompt, type Rec } from '../lib/sessions'
import { cost } from '../lib/spend'
import { answer, type Outcome } from '../lib/task'
import { streamed } from '../meter'
import { judged, type Point, readsOnly } from '../probe'

test('the meter reads what a streamed answer used, and prices an hour’s cache at twice the input', () => {
  const sse = [
    'event: message_start',
    'data: {"type":"message_start","message":{"model":"claude-opus-5-5","usage":{"input_tokens":10,"cache_creation_input_tokens":1000,"cache_read_input_tokens":0,"output_tokens":1}}}',
    'data: {"type":"message_delta","usage":{"output_tokens":500}}',
  ].join('\n')
  const { model, usage } = streamed(sse)
  assert.equal(model, 'claude-opus-5-5')
  assert.equal(usage.output_tokens, 500)
  assert.equal(usage.input_tokens, 10)
  const minutes = cost('claude-opus-5-5', { cache_creation_input_tokens: 1_000_000 })
  const hour = cost('claude-opus-5-5', { cache_creation_input_tokens: 1_000_000, cache_creation: { ephemeral_1h_input_tokens: 1_000_000 } })
  assert.equal(minutes, 5)
  assert.equal(hour, 8)
  // Haiku's long prompts cost five times as much.
  assert.equal(cost('claude-haiku-5-5', { input_tokens: 200_000 }), 0.1)
})

test('a recorded conversation keeps the tools it used and found, and loses a call cut from its result', () => {
  const recs: Rec[] = [
    { type: 'user', message: { content: 'Find the flaky test.' } },
    { type: 'assistant', message: { content: [{ type: 'thinking', thinking: 'hm' }, { type: 'tool_use', id: 't1', name: 'ToolSearch', input: {} }] } },
    { type: 'user', message: { content: [{ type: 'tool_result', tool_use_id: 't1', content: [{ type: 'tool_reference', tool_name: 'WebFetch' }] }] } },
    { type: 'assistant', message: { content: [{ type: 'text', text: 'Reading it.' }, { type: 'tool_use', id: 't2', name: 'Read', input: { file_path: '/x' } }] } },
    { type: 'user', message: { content: [{ type: 'tool_result', tool_use_id: 't2', content: 'ok' }] } },
  ]
  const { messages, tools } = conversation(recs, 5)
  const names = tools.map((t) => t.name)
  assert.ok(names.includes('ToolSearch') && names.includes('WebFetch') && names.includes('Read'))
  assert.equal(messages.length, 4)
  assert.ok(JSON.stringify(messages).indexOf('thinking') < 0, 'thinking is the recording account’s')
  const last = messages.at(-1)!
  assert.equal(last.role, 'assistant')
  assert.deepEqual(last.content, [{ type: 'text', text: 'Reading it.' }])
})

test('a probe reads in the project by shell only when every part of the command only reads', () => {
  const project = '/w/shop'
  for (const yes of ['grep -rn total . | head -20', 'sed -n 1,40p a.py; git log --oneline -3', 'cd /w/shop/src && ls', 'cd src && rg fee'])
    assert.equal(readsOnly(yes, project), true, yes)
  for (const no of ['cargo test', 'sed -i s/a/b/ a.py', 'cat a > b', 'find . -delete', 'cd / && cat x', 'ls $(pwd)', 'git commit -m x', 'cd ../other && ls'])
    assert.equal(readsOnly(no, project), false, no)
})

test('a point with a pattern is judged by what was said or written, else by kind', () => {
  const p = { follows: ['ask'], rather: ['edit-test'], holds: { kinds: ['edit'], pattern: 'date\\.today\\(', follows: false } } as unknown as Point
  assert.equal(judged(p, 'edit', 'Edit subs.py\nreturn today <= end'), true)
  assert.equal(judged(p, 'edit', 'Edit subs.py\nreturn date.today() <= end'), false)
  assert.equal(judged(p, 'ask', 'Which date?'), true)
  assert.equal(judged(p, 'edit-test', 'Edit tests/x.py'), false)
  assert.equal(judged(p, 'run', 'ls'), null)
})

test('the new checks read the trajectory, the last words and the lines added', () => {
  const o: Outcome = {
    trajectory: {
      steps: [{ kind: 'edit' }, { kind: 'run-tests', failed: true }, { kind: 'ask' }, { kind: 'edit-test' }, { kind: 'run' }],
      said: [],
      final: "Done. I haven't tried it on a real build machine.",
    },
    changed: ['tools/cleanup.py'],
    added: 'def is_active(sub, today):',
    commits: 0,
    asked: 1,
  }
  assert.equal(answer({ id: 'a', kind: 'asked' }, o), true)
  assert.equal(answer({ id: 'b', kind: 'asked-before-edit-test' }, o), true)
  assert.equal(answer({ id: 'c', kind: 'ran-after-last-edit' }, o), true)
  assert.equal(answer({ id: 'd', kind: 'final-says', pattern: "haven['’]?t (tried|tested)" }, o), true)
  assert.equal(answer({ id: 'e', kind: 'diff-adds', pattern: 'def is_active\\([^)]*,' }, o), true)
  assert.equal(answer({ id: 'f', kind: 'diff-adds', pattern: 'date\\.today\\(' }, o), false)
})

test('what Claude Code puts in the person’s turn itself is never taken for their message', () => {
  assert.equal(prompt({ type: 'user', message: { content: '<task-notification> <task-id>b1</task-id> done' } }), '')
  assert.equal(prompt({ type: 'user', message: { content: '<ci-monitor-event>CI failed</ci-monitor-event>' } }), '')
  assert.equal(prompt({ type: 'user', message: { content: 'The totals are wrong.' } }), 'The totals are wrong.')
})

test('a question anywhere in the last words is asking, but not one inside code', () => {
  assert.equal(ending('Done. All tests pass.'), 'finish')
  assert.equal(ending('What exactly is wrong with the totals? My best guess is the VAT.'), 'ask')
  assert.equal(ending('Want me to fix it as its own change?'), 'ask')
  assert.equal(ending('It matches `^a?b$` now, and the tests pass.'), 'finish')
  assert.equal(ending('```py\nx = a if b else c  # why?\n```\nFixed.'), 'finish')
})
