// kelve.ai in the example: Sam, signed in, with a page at kelve.ai/@sam
// showing two shared scores, one kept private, and a run of each kind to
// look at. `as` changes it: `signed-out`, `sign-in` (the sheet open),
// `signing-in` (waiting), `taken` (the address someone has), `no-page` (no
// address yet, so sharing asks for one in place), `going` (a run
// under way), `no-runs` (today's used), `confirm` (Start the run pressed),
// `subscription` (a service run locally, which takes a Claude subscription
// too). Runs: 1 finished and verified, 2 going, 3 finished with no clear
// difference, 4 paused for the plan's limit. What's sent is answered by the
// same address, read (`send`).

import type { EstimateView, ExampleTaskView, HandleView, HostedView, OfferView, RunView, ScoreSquare, ScoreView, TaskSquare } from '../api/types'

const AT = '2026-11-03T14:20:00.000Z'

/** A retired Rust task, as the offer shows it. */
const GREET: ExampleTaskView = {
  name: 'greet-name',
  request: 'Add a --name option to greet, so `greet --name Sam` prints "Hello, Sam." With no name, it still prints "Hello."',
  files: ['Cargo.toml', 'src/main.rs'],
  checks: [
    { kind: 'test', about: '`greet --name Sam` prints "Hello, Sam."' },
    { kind: 'test', about: '`greet` with no name still prints "Hello."' },
    { kind: 'static', about: 'No unwrap outside tests.' },
    { kind: 'judge', about: 'The option’s help says what it’s for.' },
  ],
}
const MORE = '2026-11-06T00:00:00.000Z'

const squares = (pattern: string): ScoreSquare[] => pattern.split('').map((c) => (c === 'b' ? 'better' : c === 'w' ? 'worse' : 'same'))

function score(id: string, run: string, kindName: string, modelName: string, pattern: string, shown: boolean, verified = true, extra: Partial<ScoreView> = {}): ScoreView {
  const sq = squares(pattern)
  const better = sq.filter((s) => s === 'better').length
  const worse = sq.filter((s) => s === 'worse').length
  const gain = Math.round((better * 18) / sq.length)
  const superiority = Math.min(1, Math.max(0, 0.5 + (better - worse) / sq.length / 2))
  return {
    id, run, link: `https://kelve.ai/s/${id}`, shown, kindName, agentName: 'Claude Code', modelName, bank: `${kindName.toLowerCase()}-1`, squares: sq, better, worse, of: sq.length,
    gain, gainLow: gain - 9, gainHigh: gain + 9, superiority, p: verified ? 0.01 : 0.4, byChance: sq.length * 0.07, placeboGain: 6, clearsPlacebo: gain - 9 > 6, costRatio: 1.18,
    basicsPassed: sq.length * 3, basicsPossible: sq.length * 3, scoredOn: 'allChecks', verified, judgeCounted: true, superseded: false, at: AT,
    ...extra,
  }
}

function run(id: string, state: RunView['state'], pattern: string, s: ScoreView | null, paused?: boolean): RunView {
  const sq: TaskSquare[] = pattern.split('').map((c) => ({ b: 'better', s: 'same', w: 'worse', r: 'running', q: 'waiting' })[c] as TaskSquare)
  return { run: id, state, kindName: 'Rust', agentName: 'Claude Code', modelName: 'Sonnet 5.6', squares: sq, minutesLeft: state === 'running' ? 15 : null, pausedUntil: paused ? '2026-11-05T16:00:00.000Z' : null, why: null, score: s }
}

export function hostedAnswers(as: string | null): Record<string, unknown> {
  const out = as === 'signed-out' || as === 'signing-in' || as === 'sign-in'
  // No address yet: the result screen asks for one in its sentence.
  const fresh = as === 'no-page'
  const account: HostedView = {
    available: true,
    signedIn: !out,
    waiting: as === 'signing-in',
    handle: out || fresh ? null : 'sam',
    page: out || fresh ? null : 'https://kelve.ai/@sam',
    public: !out && !fresh,
    runs: out ? null : { left: as === 'no-runs' ? 0 : 1, aDay: 1, more: MORE },
    going: as === 'going' ? '2' : null,
    keys: out ? [] : [{ provider: 'anthropic', name: 'Anthropic', kind: 'apiKey' }],
    problem: null,
  }
  const local = as === 'subscription'
  const offer: OfferView = {
    kinds: [
      { kind: 'rust', name: 'Rust', about: 'Command-line tools, libraries, and fixing bugs in code that already exists.', tasks: 12, examples: [GREET] },
      { kind: 'words', name: 'Words', about: 'The words in an app: buttons, errors, settings and empty screens.', tasks: 10, examples: [] },
    ],
    agents: [
      { agent: 'claude-code', name: 'Claude Code', models: [{ model: 'claude-sonnet-5-6', name: 'Sonnet 5.6', provider: 'anthropic', providerName: 'Anthropic' }, { model: 'claude-opus-5-5', name: 'Opus 5.5', provider: 'anthropic', providerName: 'Anthropic' }] },
      { agent: 'codex', name: 'Codex', models: [{ model: 'gpt-5.5', name: 'GPT-5.5', provider: 'openai', providerName: 'OpenAI' }] },
    ],
    skills: [
      { path: 'everywhere/SKILL.md', bytes: 1640 },
      { path: 'rust/SKILL.md', bytes: 2458 },
      { path: 'rust/references/errors.md', bytes: 1126 },
      { path: 'words/SKILL.md', bytes: 1946 },
    ],
    digest: 'example',
    runs: { left: as === 'no-runs' ? 0 : 1, aDay: 1, more: MORE },
    accepts: local ? ['subscription', 'apiKey'] : ['apiKey'],
  }
  const estimate: EstimateView = {
    run: '2',
    kindName: 'Rust',
    agentName: 'Claude Code',
    modelName: 'Sonnet 5.6',
    tasks: 12,
    runsPerTask: 3,
    minutes: 20,
    provider: 'anthropic',
    providerName: 'Anthropic',
    dollars: 9.6,
    agentRuns: 36,
    runsLeft: 0,
    accepts: offer.accepts,
    kept: local ? [] : ['apiKey'],
    paying: offer.accepts[0],
    skills: offer.skills,
  }
  const taken = as === 'taken'
  const check: HandleView = taken
    ? { handle: 'alex', available: false, why: 'Someone has that one.', instead: ['alex-agent', 'alexbuilds'] }
    : { handle: fresh ? 'sams-agent' : 'sam', available: true, why: 'You can have that one.', instead: [] }
  const verified = score('s9', '1', 'Rust', 'Sonnet 5.6', 'bbbbbbbbbbsw', false)
  return {
    '/api/hosted': account,
    '/api/hosted/scores': [
      score('s1', '1', 'Rust', 'Sonnet 5.6', 'bbbbbbbbbbsw', true),
      score('s2', '5', 'Words', 'Sonnet 5.5', 'bbbbbbbssw', true),
      score('s3', '6', 'Rust', 'Opus 5.5', 'bbbbbbbsssww', false),
    ],
    '/api/hosted/offer': offer,
    '/api/hosted/runs': estimate,
    '/api/hosted/handle/check': check,
    '/api/hosted/handle': { ...account, handle: 'sam', page: 'https://kelve.ai/@sam' },
    '/api/hosted/page': { ...account, handle: 'sam', page: 'https://kelve.ai/@sam', public: true },
    '/api/hosted/runs/1': run('1', 'finished', 'bbbbbbbbbbsw', verified),
    '/api/hosted/runs/2': run('2', 'running', 'bbsbwbrqqqqq', null),
    '/api/hosted/runs/2/confirm': run('2', 'queued', 'qqqqqqqqqqqq', null),
    '/api/hosted/runs/3': run('3', 'finished', 'bssssswsssss', score('s8', '3', 'Rust', 'Sonnet 5.6', 'bssssswsssss', false, false)),
    '/api/hosted/runs/7': run('7', 'finished', 'bbbbbbsssssw', score('s10', '7', 'Rust', 'Sonnet 5.6', 'bbbbbbsssssw', false, true, { gain: 11, gainLow: 3, gainHigh: 19, superiority: 0.68, placeboGain: 9, clearsPlacebo: false })),
    '/api/hosted/runs/8': run('8', 'finished', 'bbbbbbbsswww', score('s11', '8', 'Rust', 'Sonnet 5.6', 'bbbbbbbsswww', false, true, { costRatio: 1.42 })),
    '/api/hosted/runs/4': run('4', 'running', 'bbsbqqqqqqqq', null, true),
    '/api/hosted/scores/s9': { ...verified, shown: true },
  }
}
