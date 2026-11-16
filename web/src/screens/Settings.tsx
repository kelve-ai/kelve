// Settings, as kelve v2 has them: its sections down the left, the one open
// in bold, each at its own address; on the right the section's name and a
// row for each setting, its name in bold, a line under it, the choice on
// the right, a rule between rows. A plain page, with no card over it. On a
// phone the sections are a row across the top.
//
//   Account        signing in, what's saved and what's never sent; deleting everything
//   kelve's model  whose, which, and the key
//   Agents         the agents connected, and how to connect another
//   Appearance     light, dark, or as the computer is
//   About          this kelve, its docs and source, the tour again, a problem kept

import { type ReactNode, useEffect, useState } from 'react'
import { changed, del, post } from '../api/client'
import type { AgentSettings, AgentSettingsIn, Me, ModelChecked, ModelIn, ModelProvider, ModelView, Problem, ServerEvent, UpdateView } from '../api/types'
import { exampleSettings } from '../example/agent'
import { exampleModel, MODELS } from '../example/model'
import { hrefOf, SECTIONS, type Section } from '../routes'
import { getTheme, onTheme, setTheme, type Theme } from '../theme'
import { Key } from '../ui/Key'
import { KeyField } from '../ui/KeyField'
import { CopyLine, Segmented, useToast } from '../ui/kit'
import { Continuing, signIn } from '../ui/signIn'
import { useLoad } from '../useLoad'
import { roughly } from '../words'
import '../styles/settings.css'

/** What each section is called. */
const NAMES: Record<Section, string> = {
  account: 'Account',
  model: 'kelve’s model',
  agents: 'Agents',
  appearance: 'Appearance',
  about: 'About',
}

/** The example's state, from `?as=` in its address. */
const exampleAs = () => new URLSearchParams(location.hash.split('?')[1] ?? '').get('as')

/** Loads what a section shows: from kelve, or, in the example, what it gives. */
function useSectionLoad<T>(path: string, example: T | undefined, screens: ServerEvent['type'][] = ['settings']) {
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

/** A choice that's a few words: the quiet ones, and the one main one, in red. */
function Act({ children, main, onClick, label }: { children: ReactNode; main?: boolean; onClick: () => void; label?: string }) {
  return (
    <button type="button" className={`act${main ? ' main' : ''}`} onClick={onClick} aria-label={label}>
      {children}
    </button>
  )
}

function AccountSection({ me, example }: { me: Me; example?: boolean }) {
  const [sure, setSure] = useState(false)
  const [failed, setFailed] = useState<string>()
  const { signedIn, opening } = me.account
  const out = () =>
    void post('/api/account/sign-out').then(
      () => changed('settings'),
      (e: Error) => setFailed(e.message),
    )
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
      <Opt title={signedIn ? 'Signed in to kelve' : 'Not signed in'} what="Saved to your account: your agent and what it has learnt. Never sent: your sessions, the log or your files.">
        {signedIn ? <Act onClick={example ? () => {} : out}>Sign out</Act> : opening ? <Continuing /> : <Act main onClick={() => signIn(example)}>Sign in</Act>}
      </Opt>
      <Opt title="Delete everything" what={sure ? 'It can’t be undone.' : 'Everything kelve keeps: your agent, what it has learnt, the log of its sessions, and your key.'}>
        {sure ? (
          <span className="acts">
            <Act main onClick={example ? () => setSure(false) : everything}>Delete everything</Act>
            <Act onClick={() => setSure(false)}>Keep it</Act>
          </span>
        ) : (
          <Act onClick={() => setSure(true)}>Delete</Act>
        )}
      </Opt>
      {failed && <p className="warn" role="alert">{failed}</p>}
    </>
  )
}

/** kelve's own model: whose, which, and the key. The key is written in the page, never shown again once kept. */
function ModelSection({ example }: { example?: boolean }) {
  const loaded = useSectionLoad<ModelView>('/api/settings/model', example ? exampleModel(exampleAs()) : undefined)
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
  const keep = () => {
    if (key.trim()) void set({ key: key.trim() }).then((ok) => ok && setKey(''))
  }
  const chosen = m.models.find((o) => o.value === m.model) ?? m.models[0]
  return (
    <>
      <Opt title="Whose model">
        <Segmented<ModelProvider> label="Whose model" options={m.providers.map((p) => ({ value: p.value as ModelProvider, label: p.label }))} value={m.provider} onChange={(provider) => void set({ provider })} />
      </Opt>
      <Opt stack title="Which model" what={chosen?.what}>
        <Segmented label="Which model" options={m.models.map((o) => ({ value: o.value, label: o.label }))} value={m.model} onChange={(model) => void set({ model })} />
      </Opt>
      {m.key ? (
        <Opt stack title={`Your ${who} key`} what={`Kept sealed, and sent only to ${who}.`} label={`Your ${who} key`}>
          <p className="skey-kept">{m.key}</p>
          <span className="acts">
            <Act onClick={() => void check()}>Check it</Act>
            <Act onClick={() => void set({ key: '' }).then((ok) => ok && setKey(''))}>Remove it</Act>
          </span>
          {checked && <p className={checked.ok ? 'skey-said' : 'warn'} role="status">{checked.said}</p>}
        </Opt>
      ) : (
        <Opt stack title={`Your ${who} key`} what={`kelve learns from your flows and draws your agent with it. Sent only to ${who}.`} label={`Your ${who} key`}>
          <form
            className="skey-form"
            onSubmit={(e) => {
              e.preventDefault()
              keep()
            }}
          >
            <KeyField className="skey" label={`Your ${who} API key`} placeholder={`Paste your ${who} API key`} value={key} onChange={setKey} />
            {key.trim() && (
              <button type="submit" className="act main">
                Keep it<Key k="↵" />
              </button>
            )}
          </form>
        </Opt>
      )}
      {said && <p className="warn" role="alert">{said}</p>}
    </>
  )
}

function AgentsSection({ example }: { example?: boolean }) {
  const loaded = useSectionLoad<AgentSettings>('/api/settings/agent', example ? exampleSettings(exampleAs()) : undefined, ['settings'])
  const [s, setS] = useState<AgentSettings>()
  const [said, setSaid] = useState<string>()
  const [toast, say] = useToast()
  useEffect(() => {
    if (loaded.data) setS(loaded.data)
  }, [loaded.data])
  const set = async (change: AgentSettingsIn): Promise<boolean> => {
    setSaid(undefined)
    if (example) {
      // The example answers itself: choices show, and go nowhere.
      setS((now) => (now ? { connected: now.connected.filter((a) => a.agent !== change.disconnect), startAgent: change.startAgent ?? now.startAgent } : now))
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
  if (!s) return null
  return (
    <>
      {s.connected.map((a) => (
        <Opt key={a.agent} title={a.name} what={<span className="on"><i aria-hidden="true" />Connected, {a.works}</span>}>
          <Act label={`Disconnect ${a.name}`} onClick={() => void set({ disconnect: a.agent }).then((ok) => ok && say(`kelve’s hook is out of ${a.name}’s settings.`))}>
            Disconnect
          </Act>
        </Opt>
      ))}
      {s.connected.length === 0 && <Opt title="No agent is connected" what="Connect one below." />}
      <Opt title="Try it runs your agent" what="kelve may start it for Try it and checks, each time in its own sandbox, on your plan.">
        <Segmented
          label="Try it runs your agent"
          value={s.startAgent ? 'on' : 'off'}
          onChange={(v) => void set({ startAgent: v === 'on' })}
          options={[
            { value: 'on', label: 'On' },
            { value: 'off', label: 'Off' },
          ]}
        />
      </Opt>
      <Opt stack title="Connect another agent" what="Run this in your terminal.">
        <CopyLine text="kelve setup" />
      </Opt>
      {said && <p className="warn" role="alert">{said}</p>}
      {toast}
    </>
  )
}

/** How kelve looks in this browser: light, dark, or as the computer is. */
function AppearanceSection() {
  const [theme, setShown] = useState<Theme>(getTheme)
  useEffect(() => onTheme(() => setShown(getTheme())), [])
  return (
    <Opt title="Colours">
      <Segmented label="Colours" value={theme} onChange={setTheme} options={[{ value: 'light', label: 'Light' }, { value: 'dark', label: 'Dark' }, { value: 'system', label: 'As the computer is' }]} />
    </Opt>
  )
}

function AboutSection({ example }: { example?: boolean }) {
  // The example answers it too, as `as=update` says.
  const u = useLoad<UpdateView>('/api/update', ['settings']).data
  const problems = useLoad<Problem[]>(example ? null : '/api/problems', ['settings'])
  const [report, setReport] = useState(false)
  const problem = problems.data?.[0]
  return (
    <>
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
      <Opt title="Privacy and terms">
        <span className="acts">
          <a className="go" href="https://kelve.ai/privacy" target="_blank" rel="noopener">Privacy</a>
          <a className="go" href="https://kelve.ai/terms" target="_blank" rel="noopener">Terms</a>
        </span>
      </Opt>
      <Opt title="The tour"><a className="act" href={hrefOf('tour', example)}>Show it again</a></Opt>
      {problem && (
        <Opt
          stack
          title={`${problem.what === 'the page' ? 'Something went wrong on the page' : 'kelve stopped unexpectedly'} ${roughly(problem.at)}`}
          what="Its report holds nothing of your work. Post it if you’d like it fixed."
        >
          <span className="acts">
            <a className="act main" href={problem.issue} target="_blank" rel="noopener">Report it on GitHub</a>
            <Act onClick={() => setReport(!report)}>{report ? 'Hide it' : 'See what it says'}</Act>
            <Act onClick={() => void del(`/api/problems/${encodeURIComponent(problem.id)}`).then(problems.reload, () => {})}>Forget it</Act>
          </span>
          {report && <pre className="sreport">{problem.text}</pre>}
        </Opt>
      )}
    </>
  )
}

/** Settings, at a section. */
export function Settings({ section, me, example }: { section: Section; me: Me; example?: boolean }) {
  return (
    <div className="sets">
      <nav className="sets-nav" aria-label="Settings">
        {SECTIONS.map((s) => (
          <a key={s} className="nv" href={hrefOf(`settings/${s}`, example)} aria-current={s === section ? 'page' : undefined}>
            {NAMES[s]}
          </a>
        ))}
      </nav>
      <section className="sets-body" aria-label={NAMES[section]}>
        <h1 className="sh">{NAMES[section]}</h1>
        {section === 'account' && <AccountSection me={me} example={example} />}
        {section === 'model' && <ModelSection example={example} />}
        {section === 'agents' && <AgentsSection example={example} />}
        {section === 'appearance' && <AppearanceSection />}
        {section === 'about' && <AboutSection example={example} />}
      </section>
    </div>
  )
}
