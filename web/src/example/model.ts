// kelve's own model, as the example shows it with no server: a key kept and
// a week's use; no key, with jobs waiting for one; and today's limit
// reached. Chosen by `?as=` in the example's address.

import type { ModelView } from '../api/types'

const ANTHROPIC = [
  { value: 'claude-opus-5-5', label: 'Opus 5.5', what: 'The most capable for kelve’s jobs, at a fair price.' },
  { value: 'claude-sonnet-5-5', label: 'Sonnet 5.5', what: 'Quicker, and half the price of Opus.' },
  { value: 'claude-haiku-5-5', label: 'Haiku 5.5', what: 'The quickest and cheapest. Good enough for small jobs.' },
  { value: 'claude-fable-5-2', label: 'Fable 5.2', what: 'The most capable of all, at twice the price of Opus.' },
]

const OPENAI = [
  { value: 'gpt-6-astra', label: 'GPT-6 Astra', what: 'OpenAI’s most capable, and its dearest.' },
  { value: 'gpt-6.1-sol', label: 'GPT-6.1 Sol', what: 'Nearly as capable, for a fifth of the price.' },
  { value: 'gpt-6.1-terra', label: 'GPT-6.1 Terra', what: 'Quicker and cheaper again.' },
  { value: 'gpt-6-luna', label: 'GPT-6 Luna', what: 'The quickest and cheapest. Good enough for small jobs.' },
]

/** Each provider's models, as kelve offers them, the default first. */
export const MODELS = { anthropic: ANTHROPIC, openai: OPENAI } as const

/** kelve's model in the example, as `as` says. */
export function exampleModel(as: string | null): ModelView {
  const base: ModelView = {
    provider: 'anthropic',
    providers: [
      { value: 'anthropic', label: 'Anthropic', what: '' },
      { value: 'openai', label: 'OpenAI', what: '' },
    ],
    model: 'claude-opus-5-5',
    models: ANTHROPIC,
    key: 'sk-ant-api03-••••••••',
    ready: true,
    today: { tokensIn: 184_200, tokensOut: 12_400 },
    week: { tokensIn: 920_500, tokensOut: 61_300 },
    dailyLimit: 2_000_000,
    dailyLimits: [500_000, 2_000_000, 10_000_000],
    overLimit: false,
    waiting: 0,
    said: null,
  }
  if (as === 'no-key') {
    return { ...base, key: null, ready: false, today: { tokensIn: 0, tokensOut: 0 }, week: { tokensIn: 0, tokensOut: 0 }, waiting: 2, said: '2 of kelve’s jobs are waiting for a key. Add one, and kelve’s model does them.' }
  }
  if (as === 'over') {
    return {
      ...base,
      today: { tokensIn: 1_910_000, tokensOut: 96_400 },
      overLimit: true,
      waiting: 3,
      said: 'Today’s limit for kelve’s model is reached, so its jobs wait until tomorrow. Raise the daily limit to carry on now.',
    }
  }
  return base
}
