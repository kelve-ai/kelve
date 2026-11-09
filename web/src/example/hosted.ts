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

import type { AgentChoice, EstimateView, ExampleTaskView, HandleView, HostedView, ModelChoice, ModelPick, OfferView, Payer, PayerChoice, QuoteView, RunView, ScoreSquare, ScoreView, TaskSquare } from '../api/types'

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
  const kind = kindName.toLowerCase()
  return {
    id, run, kind, agent: 'claude-code', model: `claude-${modelName.toLowerCase().replace(/[ .]/g, '-')}`, percent: gain, bankSaid: `kelve ${kindName} tasks v1`,
    link: `https://kelve.ai/s/${id}`, shown, kindName, agentName: 'Claude Code', modelName, bank: `${kind}-1`, squares: sq, better, worse, of: sq.length,
    gain, gainLow: gain - 9, gainHigh: gain + 9, superiority, p: verified ? 0.01 : 0.4, byChance: sq.length * 0.07, placeboGain: 6, clearsPlacebo: gain - 9 > 6, costRatio: 1.18,
    basicsPassed: sq.length * 3, basicsPossible: sq.length * 3, scoredOn: 'allChecks', verified, judgeCounted: true, superseded: false, at: AT,
    ...extra,
  }
}

function run(id: string, state: RunView['state'], pattern: string, s: ScoreView | null, paused?: boolean): RunView {
  const sq: TaskSquare[] = pattern.split('').map((c) => ({ b: 'better', s: 'same', w: 'worse', r: 'running', q: 'waiting' })[c] as TaskSquare)
  return { run: id, state, kindName: 'Rust', agentName: 'Claude Code', modelName: 'Sonnet 5.6', squares: sq, minutesLeft: state === 'running' ? 15 : null, pausedUntil: paused ? '2026-11-05T16:00:00.000Z' : null, why: null, score: s }
}

/** A model kelve.ai offers, paid by its provider and by OpenRouter. */
const model = (id: string, name: string, provider: string, providerName: string): ModelChoice => ({ model: id, name, provider, providerName, alsoPaidBy: provider === 'openrouter' ? [] : ['openrouter'] })

/** The agents and models on offer, as the board has them. */
const AGENTS: AgentChoice[] = [
  { agent: 'claude-code', name: 'Claude Code', credentials: ['subscription', 'apiKey'], models: [model('claude-opus-5-5', 'Opus 5.5', 'anthropic', 'Anthropic'), model('claude-sonnet-5-5', 'Sonnet 5.5', 'anthropic', 'Anthropic'), model('claude-haiku-5', 'Haiku 5', 'anthropic', 'Anthropic')] },
  { agent: 'codex', name: 'Codex', credentials: ['apiKey'], models: [model('gpt-5.5', 'GPT-5.5', 'openai', 'OpenAI'), model('gpt-5.5-mini', 'GPT-5.5 mini', 'openai', 'OpenAI'), model('gpt-5.2', 'GPT-5.2', 'openai', 'OpenAI'), model('gpt-5.2-mini', 'GPT-5.2 mini', 'openai', 'OpenAI'), model('o5', 'o5', 'openai', 'OpenAI'), model('o5-mini', 'o5 mini', 'openai', 'OpenAI')] },
  { agent: 'gemini-cli', name: 'Gemini CLI', credentials: ['apiKey'], models: [model('gemini-3-pro', 'Gemini 3 Pro', 'google', 'Google'), model('gemini-3-flash', 'Gemini 3 Flash', 'google', 'Google')] },
  { agent: 'opencode', name: 'OpenCode', credentials: ['apiKey'], models: ['DeepSeek V4', 'Qwen 4 Coder', 'Kimi K3', 'GLM-5', 'Llama 5 Maverick', 'Mistral Devstral 2'].map((n) => model(n.toLowerCase().replace(/ /g, '-'), n, 'openrouter', 'OpenRouter')) },
]

const FAMILY: Record<string, string> = { anthropic: 'Claude', openai: 'GPT', google: 'Gemini', openrouter: 'Open models' }

/** Every way to pay with what it pays for, as `core::hosted::payers` works it out: Opus, the agent's own model, first. */
function payers(kept: Payer[]): PayerChoice[] {
  const ways: Payer[] = ['subscription', 'anthropic', 'openAi', 'google', 'openRouter']
  const provider: Record<Payer, string> = { subscription: 'anthropic', anthropic: 'anthropic', openAi: 'openai', google: 'google', openRouter: 'openrouter' }
  return ways.map((payer) => {
    const models: ModelPick[] = []
    for (const a of AGENTS) {
      for (const m of a.models) {
        const pays = payer === 'subscription' ? a.credentials.includes('subscription') && m.provider === 'anthropic' : m.provider === provider[payer] || m.alsoPaidBy.includes(provider[payer])
        if (pays) models.push({ model: m.model, name: m.name, family: FAMILY[m.provider], agents: [{ agent: a.agent, name: a.name }], yours: m.model === 'claude-opus-5-5' })
      }
    }
    // The open models only with GPT and Claude's own few, as the board lists them.
    const listed = payer === 'openRouter' ? models.filter((m) => !['gpt-5.2', 'gpt-5.2-mini', 'o5-mini'].includes(m.model)) : models
    return { payer, kept: kept.includes(payer), models: listed }
  })
}

/** What a run costs, for the example's way to pay. */
function quoteFor(as: string | null): QuoteView {
  const base = { kindName: 'Rust', tasks: 24, runsPerTask: 4, minutes: 40, agentRuns: 96, runsLeft: 2 }
  switch (as) {
    case 'pays-openai':
      return { ...base, agentName: 'Codex', modelName: 'GPT-5.5', payer: 'openAi', providerName: 'OpenAI', dollars: 11 }
    case 'pays-openrouter':
      return { ...base, agentName: 'Claude Code', modelName: 'Opus 5.5', payer: 'openRouter', providerName: 'OpenRouter', dollars: 15 }
    case 'filtering':
      return { ...base, agentName: 'OpenCode', modelName: 'Qwen 4 Coder', payer: 'openRouter', providerName: 'OpenRouter', dollars: 6 }
    default:
      return { ...base, agentName: 'Claude Code', modelName: 'Opus 5.5', payer: 'subscription', providerName: 'Anthropic', dollars: 0 }
  }
}

/** Exactly what goes for a Rust run: the three parts that hold, as one skill. */
const RUST_GOES = `---
name: rust
description: "How its person likes Rust done: what held in their own work. Use when reading, writing or reviewing Rust."
---

# Rust

## How you like it

### Errors are one enum, with a message for each

One \`Error\` enum for the crate, made with \`thiserror\`, each variant with a message a person can act on.

### Paths are PathBuf, never String

### A duration is a Duration, never a bare number
`

export function hostedAnswers(as: string | null): Record<string, unknown> {
  const out = as === 'signed-out' || as === 'signing-in' || as === 'sign-in'
  // No address yet: the result screen asks for one in its sentence.
  // Your agent's states (board LoopYourAgent) have no page until it's live.
  const loop = ['new', 'one-holds', 'three-hold', 'pays-subscription', 'pays-openai', 'pays-openrouter', 'filtering', 'running', 'score'].includes(as ?? '')
  const fresh = as === 'no-page' || loop
  const account: HostedView = {
    available: true,
    signedIn: !out,
    waiting: as === 'signing-in',
    handle: out || fresh ? null : 'sam',
    page: out || fresh ? null : 'https://kelve.ai/@sam',
    public: !out && !fresh,
    runs: out ? null : { left: as === 'no-runs' ? 0 : loop ? 2 : 1, aDay: loop ? 3 : 1, more: MORE },
    going: as === 'going' || as === 'running' ? '2' : null,
    keys: out ? [] : [{ provider: 'anthropic', name: 'Anthropic', kind: 'apiKey' }],
    problem: null,
  }
  const local = as === 'subscription' || loop
  const offer: OfferView = {
    kinds: [
      { kind: 'rust', name: 'Rust', about: 'Command-line tools, libraries, and fixing bugs in code that already exists.', tasks: 24, examples: [GREET], skills: [{ path: 'rust/SKILL.md', bytes: RUST_GOES.length }], parts: 3, preview: RUST_GOES, digest: 'example' },
      { kind: 'words', name: 'Words', about: 'The words in an app: buttons, errors, settings and empty screens.', tasks: 10, examples: [], skills: [], parts: 0, preview: '', digest: 'example-words' },
    ],
    agents: AGENTS,
    payers: payers(as === 'pays-openai' ? ['openAi'] : []),
    runs: { left: as === 'no-runs' ? 0 : loop ? 2 : 1, aDay: loop ? 3 : 1, more: MORE },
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
    skills: offer.kinds[0].skills,
  }
  const taken = as === 'taken'
  const check: HandleView = taken
    ? { handle: 'alex', available: false, why: 'Someone has that one.', instead: ['alex-agent', 'alexbuilds'] }
    : { handle: as === 'no-page' ? 'sams-agent' : 'sam', available: true, why: 'You can have that one.', instead: [] }
  const verified = score('s9', '1', 'Rust', 'Sonnet 5.6', 'bbbbbbbbbbsw', false)
  const DEC = '2026-12-04T10:00:00.000Z'
  const opus = score('s1', '1', 'Rust', 'Opus 5.5', 'bbbbbbbbbbsw', true, true, { percent: 18 })
  const scores: ScoreView[] = loop
    ? as === 'score'
      ? [{ ...opus, shown: false }]
      : []
    : [
        opus,
        score('s4', '9', 'Rust', 'Sonnet 5.5', 'bbbbbbbsssss', true, true, { percent: 12 }),
        score('s5', '10', 'Rust', 'GPT-5.5', 'bbbbbbssssss', false, true, { percent: 9, agent: 'codex', agentName: 'Codex', model: 'gpt-5.5', at: DEC }),
        score('s2', '5', 'SQL', 'Opus 5.5', 'bbbbbbbssw', true, true, { percent: 9, at: DEC }),
      ]
  const going = run('2', 'running', 'bbsbwbsbbsbbsbrqqqqqqqqq', null)
  return {
    '/api/hosted': account,
    '/api/hosted/scores': scores,
    '/api/hosted/runs/quote': quoteFor(as),
    '/api/hosted/offer': offer,
    '/api/hosted/runs': estimate,
    '/api/hosted/handle/check': check,
    '/api/hosted/handle': { ...account, handle: 'sam', page: 'https://kelve.ai/@sam' },
    '/api/hosted/page': { ...account, handle: 'sam', page: 'https://kelve.ai/@sam', public: true },
    '/api/hosted/runs/1': run('1', 'finished', 'bbbbbbbbbbsw', verified),
    '/api/hosted/runs/2': as === 'running' ? { ...going, modelName: 'Opus 5.5' } : run('2', 'running', 'bbsbwbrqqqqq', null),
    '/api/hosted/runs/2/confirm': run('2', 'queued', 'qqqqqqqqqqqq', null),
    '/api/hosted/runs/3': run('3', 'finished', 'bssssswsssss', score('s8', '3', 'Rust', 'Sonnet 5.6', 'bssssswsssss', false, false)),
    '/api/hosted/runs/7': run('7', 'finished', 'bbbbbbsssssw', score('s10', '7', 'Rust', 'Sonnet 5.6', 'bbbbbbsssssw', false, true, { gain: 11, gainLow: 3, gainHigh: 19, superiority: 0.68, placeboGain: 9, clearsPlacebo: false })),
    '/api/hosted/runs/8': run('8', 'finished', 'bbbbbbbsswww', score('s11', '8', 'Rust', 'Sonnet 5.6', 'bbbbbbbsswww', false, true, { costRatio: 1.42 })),
    '/api/hosted/runs/4': run('4', 'running', 'bbsbqqqqqqqq', null, true),
    '/api/hosted/scores/s9': { ...verified, shown: true },
  }
}
