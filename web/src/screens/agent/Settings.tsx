// Settings' sections (board Settings): kelve's model; the agents
// connected; appearance; privacy; and about. A row for each choice, its
// line under it, the choice on the right.

import { type ReactNode, useEffect, useState } from 'react'
import { changed, del, post } from '../../api/client'
import type { AgentSettings, AgentSettingsIn, ModelChecked, ModelIn, ModelProvider, ModelView, Problem, UpdateView } from '../../api/types'
import { exampleSettings } from '../../example/agent'
import { exampleModel, MODELS } from '../../example/model'
import { KeyField } from '../../ui/KeyField'
import type { Section } from '../../routes'
import { getTheme, onTheme, setTheme, type Theme } from '../../theme'
import { Btn, CopyLine, Segmented, useToast } from '../../ui/kit'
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
      setS((now) => (now ? { connected: now.connected.filter((a) => a.agent !== change.disconnect) } : now))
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
      {said && <p className="warn" role="alert">{said}</p>}
      {toast}
    </>
  )
}

/** kelve's own model: whose, which, and the key. The key is written in the page, never shown again once kept. */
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
        return { ...now, provider, models, model: change.model ?? (switched ? models[0].value : now.model), key: kept }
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
      <p className="lede">kelve has a model of its own, on your key. It’s given only what each job needs, with secrets taken out.</p>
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
      {said && <p className="warn" role="alert">{said}</p>}
    </>
  )
}

/** How kelve looks in this browser: light, dark, or as the system has it. */
function AppearanceSection() {
  const [theme, setShown] = useState<Theme>(getTheme)
  useEffect(() => onTheme(() => setShown(getTheme())), [])
  return (
    <Opt title="Theme">
      <Segmented label="Theme" value={theme} onChange={setTheme} options={[{ value: 'light', label: 'Light' }, { value: 'dark', label: 'Dark' }, { value: 'system', label: 'Your system’s' }]} />
    </Opt>
  )
}

function PrivacySection({ example }: { example?: boolean }) {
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
        <li><b>Your model’s provider</b>, Anthropic or OpenAI, gets what each of kelve’s jobs needs, with secrets taken out, on your key.</li>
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
      <Opt title="Delete everything" what={sure ? 'It can’t be undone.' : 'Everything kelve keeps: your rules, the log of your agent’s sessions and your key.'}>
        {sure ? (
          <div className="row">
            <Btn size="small" onClick={example ? () => setSure(false) : everything}><span className="danger">Delete everything</span></Btn>
            <Btn kind="quiet" size="small" onClick={() => setSure(false)}>Keep it</Btn>
          </div>
        ) : (
          <Btn size="small" onClick={() => setSure(true)}>Delete</Btn>
        )}
      </Opt>
      {failed && <p className="warn" role="alert">{failed}</p>}
    </>
  )
}

function AboutSection() {
  // The example answers it too, as `as=update` says.
  const u = useLoad<UpdateView>('/api/update', ['settings']).data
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
    case 'appearance':
      return <AppearanceSection />
    case 'privacy':
      return <PrivacySection example={example} />
    case 'about':
      return <AboutSection />
  }
}
