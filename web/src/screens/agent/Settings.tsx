// Settings' sections (board Settings): kelve's model; the agents connected,
// and kelve starting yours for comparisons; reading; privacy; and about. A
// row for each choice, its line under it, the choice on the right.

import { type ReactNode, useEffect, useState } from 'react'
import { changed, del, post } from '../../api/client'
import type { AgentSettings, AgentSettingsIn, Highlighting, ModelChecked, ModelIn, ModelProvider, ModelView, Problem, Settings, SettingsIn, Size, UpdateView } from '../../api/types'
import { exampleSettings } from '../../example/agent'
import { exampleModel, MODELS } from '../../example/model'
import { KeyField } from '../../ui/KeyField'
import type { Section } from '../../routes'
import { getTheme, onTheme, setTheme, type Theme } from '../../theme'
import { Btn, CopyLine, Segmented, Toggle, useToast } from '../../ui/kit'
import { useLoad } from '../../useLoad'
import { roughly } from '../../words'
import type { ServerEvent } from '../../api/types'
import '../../styles/settings.css'

/** Loads what a section shows: from kelve, or, in the example, what it gives. */
function useAgentLoad<T>(path: string, example: T | undefined, screens: ServerEvent['type'][] = ['settings']) {
  const loaded = useLoad<T>(example === undefined ? path : null, screens)
  return example === undefined ? loaded : { data: example, error: undefined, fresh: true, reload: () => {} }
}

/** One setting: what it is, a line on what it does, and the choice. */
function Opt({ title, what, stack, children, label }: { title: ReactNode; what?: ReactNode; stack?: boolean; children?: ReactNode; label?: string }) {
  return (
    <div className={`sopt${stack ? ' stack' : ''}`} aria-label={label}>
      <div className="t">
        <b>{title}</b>
        {what && <span>{what}</span>}
      </div>
      {children}
    </div>
  )
}

/** The settings for the agents connected, and a way to change them. */
function useAgentSettings(example?: boolean) {
  // The example's state, from `?as=` in its address.
  const as = example ? new URLSearchParams(location.hash.split('?')[1] ?? '').get('as') : null
  const loaded = useAgentLoad<AgentSettings>('/api/settings/agent', example ? exampleSettings(as) : undefined, ['settings'])
  const [s, setS] = useState<AgentSettings>()
  const [said, setSaid] = useState<string>()
  useEffect(() => {
    if (loaded.data) setS(loaded.data)
  }, [loaded.data])
  const set = async (change: AgentSettingsIn): Promise<boolean> => {
    setSaid(undefined)
    if (example) {
      // The example answers itself: choices show, and go nowhere.
      const { checkRuns, ...rest } = change
      setS((now) =>
        now
          ? {
              ...now,
              ...Object.fromEntries(Object.entries(rest).filter(([k]) => k !== 'disconnect')),
              ...(checkRuns === undefined ? {} : { checkRuns: checkRuns ? 'Claude Code' : null }),
              connected: now.connected.filter((a) => a.agent !== change.disconnect),
            }
          : now,
      )
      return true
    }
    try {
      setS(await post<AgentSettings>('/api/settings/agent', change))
      changed('settings')
      return true
    } catch (e) {
      setSaid((e as Error).message)
      return false
    }
  }
  return { s, set, said, error: loaded.error }
}

/** What kelve starting the person's agent for comparisons means, as it stands. */
function startsWhat(s: AgentSettings): string {
  if (!s.checkRuns) return 'Off, so comparisons don’t run. kelve never starts your agent for anything else.'
  if (s.checkRunsCant) return s.checkRunsCant
  return `kelve starts ${s.checkRuns} for each run of a comparison, inside its own sandbox, on your plan. Never for anything else.`
}

function AgentSection({ example }: { example?: boolean }) {
  const { s, set, said } = useAgentSettings(example)
  const [toast, say] = useToast()
  if (!s) return null
  return (
    <>
      {s.connected.map((a) => (
        <Opt key={a.agent} title={a.name} what={<span className="on"><i aria-hidden="true" />Connected</span>}>
          <Btn
            kind="quiet"
            size="small"
            label={`Disconnect ${a.name}`}
            onClick={() => void set({ disconnect: a.agent }).then((ok) => ok && say(`kelve’s hook is out of ${a.name}’s settings.`))}
          >
            Disconnect
          </Btn>
        </Opt>
      ))}
      {s.connected.length === 0 && <Opt title="No agent is connected" what="kelve needs one to do anything. Connect it below." />}
      <Opt stack title="Connect another agent" what="Run this in your terminal.">
        <CopyLine text="kelve setup" />
      </Opt>
      <Opt title="Let kelve start your agent for comparisons" what={startsWhat(s)}>
        <Toggle label="Let kelve start your agent for comparisons" on={!!s.checkRuns} onChange={(checkRuns) => void set({ checkRuns })} />
      </Opt>
      {said && <p className="warn" role="alert">{said}</p>}
      {toast}
    </>
  )
}

/** Tokens, as people read them: "184,200", "2 million". */
function tokens(n: number): string {
  if (n >= 1_000_000 && n % 1_000_000 === 0) return `${n / 1_000_000} million`
  return n.toLocaleString('en-GB')
}

/** A while's use, in a sentence's words. */
const use = (u: { tokensIn: number; tokensOut: number }) => (u.tokensIn + u.tokensOut === 0 ? 'nothing' : `${tokens(u.tokensIn)} tokens in and ${tokens(u.tokensOut)} out`)

/** kelve's own model: whose, which, the key, and what it costs. The key is written in the page, never shown again once kept. */
function ModelSection({ example }: { example?: boolean }) {
  const as = example ? new URLSearchParams(location.hash.split('?')[1] ?? '').get('as') : null
  const loaded = useAgentLoad<ModelView>('/api/settings/model', example ? exampleModel(as) : undefined, ['settings'])
  const [m, setM] = useState<ModelView>()
  const [key, setKey] = useState('')
  const [said, setSaid] = useState<string>()
  const [checked, setChecked] = useState<ModelChecked>()
  useEffect(() => {
    if (loaded.data) setM(loaded.data)
  }, [loaded.data])
  if (!m) return null
  const who = m.provider === 'openai' ? 'OpenAI' : 'Anthropic'
  const set = async (change: ModelIn): Promise<boolean> => {
    setSaid(undefined)
    setChecked(undefined)
    if (example) {
      // The example answers itself: choices show, and go nowhere.
      setM((now) => {
        if (!now) return now
        const provider = change.provider ?? now.provider
        const models = MODELS[provider]
        const switched = provider !== now.provider
        const kept = change.key === undefined ? (switched ? null : now.key) : change.key ? 'sk-ant-api03-••••••••' : null
        return { ...now, provider, models, model: change.model ?? (switched ? models[0].value : now.model), key: kept, ready: !!kept, dailyLimit: change.dailyLimit ?? now.dailyLimit, said: kept ? null : now.said }
      })
      return true
    }
    try {
      setM(await post<ModelView>('/api/settings/model', change))
      changed('settings')
      return true
    } catch (e) {
      setSaid((e as Error).message)
      return false
    }
  }
  const check = async () => {
    setSaid(undefined)
    if (example) return setChecked({ ok: true, said: `It works: ${who} answered, and ${m.models.find((o) => o.value === m.model)?.label ?? m.model} is yours to use.` })
    try {
      setChecked(await post<ModelChecked>('/api/settings/model/check'))
    } catch (e) {
      setSaid((e as Error).message)
    }
  }
  const chosen = m.models.find((o) => o.value === m.model) ?? m.models[0]
  return (
    <>
      <p className="lede">kelve reads what your agent did, finds what it decided, and writes your answers down as rules, with a model of its own, on your key. It’s given only what each job needs, with secrets taken out.</p>
      {m.said && <p className="warn" role="alert">{m.said}</p>}
      <Opt stack title="Whose model">
        <Segmented<ModelProvider> label="Whose model" options={m.providers.map((p) => ({ value: p.value as ModelProvider, label: p.label }))} value={m.provider} onChange={(provider) => void set({ provider })} />
      </Opt>
      <Opt stack title="Which model" what={chosen?.what}>
        <Segmented label="Which model" options={m.models.map((o) => ({ value: o.value, label: o.label }))} value={m.model} onChange={(model) => void set({ model })} />
      </Opt>
      {m.key ? (
        <Opt stack title={`Your ${who} key`} what={`Kept sealed, and sent only to ${who}.`} label={`Your ${who} key`}>
          <p className="skey-kept mono">{m.key}</p>
          <div className="row">
            <Btn size="small" onClick={() => void check()}>Check it</Btn>
            <Btn kind="quiet" size="small" onClick={() => void set({ key: '' }).then((ok) => ok && setKey(''))}>Remove it</Btn>
          </div>
          {checked && <p className={checked.ok ? 'skey-said' : 'warn'} role="status">{checked.said}</p>}
        </Opt>
      ) : (
        <Opt stack title={`Your ${who} key`} what={`An API key, from ${who}’s console. kelve keeps it sealed, never shows it again, and sends it only to ${who}.`} label={`Your ${who} key`}>
          <form
            className="skey-form"
            onSubmit={(e) => {
              e.preventDefault()
              if (key.trim()) void set({ key: key.trim() }).then((ok) => ok && setKey(''))
            }}
          >
            <KeyField className="skey" label={`Your ${who} API key`} placeholder={`Paste your ${who} API key`} value={key} onChange={setKey} />
            {key.trim() && <Btn kind="primary" size="small" type="submit">Keep it</Btn>}
          </form>
        </Opt>
      )}
      <Opt title="What it’s used" what={`Today, ${use(m.today)}. This week, ${use(m.week)}.`} />
      <Opt stack title="A day’s use, at most" what="Past it, kelve’s model waits until the next day.">
        <Segmented label="A day’s use, at most" options={m.dailyLimits.map((n) => ({ value: String(n), label: tokens(n) }))} value={String(m.dailyLimit)} onChange={(n) => void set({ dailyLimit: Number(n) })} />
      </Opt>
      {said && <p className="warn" role="alert">{said}</p>}
    </>
  )
}

/** The person's settings as kelve keeps them, and a way to change them. */
function useSettings(example?: boolean) {
  const loaded = useLoad<Settings>(example ? null : '/api/settings', ['settings'])
  const [s, setS] = useState<Partial<Settings>>(example ? { textSize: 'medium', codeSize: 'medium', highlighting: 'quiet' } : {})
  const [said, setSaid] = useState<string>()
  useEffect(() => {
    if (loaded.data) setS(loaded.data)
  }, [loaded.data])
  const set = async (change: SettingsIn) => {
    setSaid(undefined)
    if (example) {
      setS((now) => ({ ...now, ...change }))
      return
    }
    try {
      setS(await post<Settings>('/api/settings', change))
      changed('settings')
    } catch (e) {
      setSaid((e as Error).message)
    }
  }
  return { s, set, said }
}

const SIZES: Array<{ value: Size; label: string }> = [
  { value: 'small', label: 'Small' },
  { value: 'medium', label: 'Medium' },
  { value: 'large', label: 'Large' },
]

/** A few lines of code and a sentence, drawn as the choices below draw them. */
function Preview() {
  return (
    <div className="spv" aria-label="How it looks">
      <pre className="spv-code">
        <code>
          <span className="c-com">{'// Wait longer after each failed try.'}</span>{'\n'}
          <span className="c-kw">fn</span> <span className="c-def">backoff</span>(attempt: <span className="c-ty">u32</span>) -&gt; <span className="c-ty">Duration</span> {'{'}{'\n'}
          {'    '}<span className="c-kw">let</span> ms = <span className="c-num">250</span> * <span className="c-num">2u64</span>.<span className="c-call">pow</span>(attempt);{'\n'}
          {'    '}log::<span className="c-call">debug!</span>(<span className="c-str">"waiting {'{ms}'} ms"</span>);{'\n'}
          {'    '}<span className="c-ty">Duration</span>::<span className="c-call">from_millis</span>(ms.<span className="c-call">min</span>(<span className="c-num">8_000</span>)){'\n'}
          {'}'}
        </code>
      </pre>
      <p>It waits longer after each failed try, so a busy server has room to recover.</p>
    </div>
  )
}

function ReadingSection({ example }: { example?: boolean }) {
  const { s, set, said } = useSettings(example)
  const [theme, setShown] = useState<Theme>(getTheme)
  useEffect(() => onTheme(() => setShown(getTheme())), [])
  return (
    <>
      <Preview />
      <Opt title="Theme">
        <Segmented label="Theme" value={theme} onChange={setTheme} options={[{ value: 'light', label: 'Light' }, { value: 'dark', label: 'Dark' }, { value: 'system', label: 'Your system’s' }]} />
      </Opt>
      <Opt title="Text size">
        <Segmented label="Text size" value={s.textSize ?? 'medium'} onChange={(size) => void set({ textSize: size, codeSize: size })} options={SIZES} />
      </Opt>
      <Opt title="Code colours">
        <Segmented<Highlighting> label="Code colours" value={s.highlighting ?? 'quiet'} onChange={(highlighting) => void set({ highlighting })} options={[{ value: 'full', label: 'Full' }, { value: 'quiet', label: 'Quiet' }, { value: 'none', label: 'None' }]} />
      </Opt>
      {said && <p className="warn" role="alert">{said}</p>}
    </>
  )
}

function PrivacySection({ example }: { example?: boolean }) {
  const { said } = useSettings(example)
  const problems = useLoad<Problem[]>(example ? null : '/api/problems', ['settings'])
  const [report, setReport] = useState(false)
  const [sure, setSure] = useState(false)
  const [failed, setFailed] = useState<string>()
  const problem = problems.data?.[0]
  const everything = () =>
    void del('/api/everything').then(
      () => {
        changed()
        location.hash = '#/'
      },
      (e: Error) => setFailed(e.message),
    )
  return (
    <>
      <ul className="swho">
        <li><b>Your agent</b> gets your rules as it works.</li>
        <li><b>Your model’s provider</b>, Anthropic or OpenAI, gets what each of kelve’s jobs needs from your agent’s work, with secrets taken out, on your key.</li>
        <li><b>No one else</b> gets anything. Your rules are never shared.</li>
      </ul>
      <p className="slinks">
        Read <a className="go" href="https://kelve.ai/privacy" target="_blank" rel="noopener">the privacy policy</a> and{' '}
        <a className="go" href="https://kelve.ai/terms" target="_blank" rel="noopener">the terms</a>.
      </p>
      {problem && (
        <Opt
          title={`${problem.what === 'the page' ? 'Something went wrong on the page' : 'kelve stopped unexpectedly'} ${roughly(problem.at)}`}
          what={
            <>
              Its report holds nothing of your work. Post it if you’d like it fixed.
              <button type="button" className="btn btn-g btn-sm sreport-b" aria-expanded={report} onClick={() => setReport(!report)}>See what it says</button>
              {report && <pre className="sreport">{problem.text}</pre>}
            </>
          }
        >
          <div className="row">
            <Btn size="small" href={problem.issue}>Report it on GitHub</Btn>
            <Btn kind="quiet" size="small" onClick={() => void del(`/api/problems/${encodeURIComponent(problem.id)}`).then(problems.reload, () => {})}>Forget it</Btn>
          </div>
        </Opt>
      )}
      <Opt title="Delete everything" what={sure ? 'It can’t be undone.' : 'Everything kelve keeps: the work handed over, its logs and your rules.'}>
        {sure ? (
          <div className="row">
            <Btn size="small" onClick={example ? () => setSure(false) : everything}><span className="danger">Delete everything</span></Btn>
            <Btn kind="quiet" size="small" onClick={() => setSure(false)}>Keep it</Btn>
          </div>
        ) : (
          <Btn size="small" onClick={() => setSure(true)}>Delete</Btn>
        )}
      </Opt>
      {(said || failed) && <p className="warn" role="alert">{said ?? failed}</p>}
    </>
  )
}

function AboutSection({ example }: { example?: boolean }) {
  const update = useLoad<UpdateView>(example ? null : '/api/update', ['settings'])
  const u = example ? { version: '0.2.1', newer: null } : update.data
  return (
    <>
      <p className="lede">kelve is open source, under the Apache License 2.0.</p>
      {u &&
        (u.newer ? (
          <Opt stack title={`kelve ${u.version}`} what={`${u.newer.version} is out. Run this, then restart your agent.`} label="A newer kelve">
            <CopyLine text="kelve update" />
          </Opt>
        ) : (
          <Opt title={`kelve ${u.version}`} what="Up to date." />
        ))}
      <Opt title="Docs"><a className="go" href="https://kelve.ai/docs/" target="_blank" rel="noopener">kelve.ai/docs</a></Opt>
      <Opt title="Source"><a className="go" href="https://github.com/kelve-ai/kelve" target="_blank" rel="noopener">github.com/kelve-ai/kelve</a></Opt>
    </>
  )
}

/** A section of settings. */
export function SettingsSection({ section, example }: { section: Section; example?: boolean }) {
  switch (section) {
    case 'agent':
      return <AgentSection example={example} />
    case 'model':
      return <ModelSection example={example} />
    case 'reading':
      return <ReadingSection example={example} />
    case 'privacy':
      return <PrivacySection example={example} />
    case 'about':
      return <AboutSection example={example} />
  }
}
