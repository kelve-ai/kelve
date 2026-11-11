// Settings' sections (board Settings), but the account's, which signing in to
// kelve.ai brings: your agent and the agents connected; kelve's model; skill
// checks; reading; privacy; and about. A row for each choice, its line
// under it, the choice on the right.

import { type ReactNode, useEffect, useState } from 'react'
import { changed, del, post } from '../../api/client'
import type { AgentSettings, AgentSettingsIn, ChecksWhen, CountsView, DebriefsWhen, Highlighting, ModelChecked, ModelIn, ModelProvider, ModelView, Problem, Settings, SettingsIn, Size, UpdateView } from '../../api/types'
import { AS_THEY_COME } from '../../agentNow'
import { EXAMPLE_CHARACTER, exampleSettings } from '../../example/agent'
import { exampleModel, MODELS } from '../../example/model'
import { KeyField } from '../hosted/common'
import { hrefOf, type Section } from '../../routes'
import { getTheme, onTheme, setTheme, type Theme } from '../../theme'
import { useMyCharacter } from '../../ui/Character'
import { Btn, CopyLine, Segmented, Toggle, useToast } from '../../ui/kit'
import { useLoad } from '../../useLoad'
import { useAsTheyCome } from '../../ui/AsTheyCome'
import { roughly } from '../../words'
import { useAgentLoad } from './looks'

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

const DEBRIEFS: Array<{ value: DebriefsWhen; label: string; what: string }> = [
  { value: 'worthOne', label: 'For work worth one', what: 'Small changes are kept on home, with no question.' },
  { value: 'every', label: 'For every hand-over', what: 'Every time your agent hands work over.' },
  { value: 'onlyAsked', label: 'Only when I ask', what: 'Tell your agent “debrief this” as it hands work over.' },
]

const CHECKS: Array<{ value: ChecksWhen; label: string; what: string }> = [
  { value: 'whenFree', label: 'When my agent is free', what: 'Each new or changed part, when your agent has nothing else to do.' },
  { value: 'never', label: 'Never', what: 'Parts of your skills stay not checked.' },
]

/** The most runs a check of one part takes, as kelve keeps them for it (`skill_checks::RUNS_A_PART`): a screen, then a pair on up to six tasks. */
const RUNS_A_PART = 13

/** How many parts a week's runs check, at most: "seven parts". */
const partsIn = (runs: number) => {
  const n = Math.floor(runs / RUNS_A_PART)
  const words = ['no parts', 'one part', 'two parts', 'three parts', 'four parts', 'five parts', 'six parts', 'seven parts', 'eight parts', 'nine parts']
  return words[n] ?? `${n} parts`
}

/** The settings for your agent and for checks, and a way to change them. */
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

function AgentSection({ example }: { example?: boolean }) {
  const waiter = useAsTheyCome() && !example
  const { s, set, said } = useAgentSettings(example)
  const mine = useMyCharacter()
  const c = example ? EXAMPLE_CHARACTER : mine
  const [toast, say] = useToast()
  if (!s) return null
  const debriefs = DEBRIEFS.find((d) => d.value === s.debriefs) ?? DEBRIEFS[0]
  return (
    <>
      <div className="me">
        <div className="me-r">
          <span className="nm">{c?.name ?? 'Name it'}</span>
          <Btn size="small" href={hrefOf('agent/look', example)}>Change its look</Btn>
        </div>
      </div>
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
      <Opt stack title="A question when your agent hands work over" what={debriefs.what}>
        <Segmented label="A question when your agent hands work over" options={DEBRIEFS} value={s.debriefs} onChange={(debriefs) => void set({ debriefs })} />
      </Opt>
      <Opt stack title="Your jobs session" what={waiter ? 'A session of your agent is doing kelve’s jobs now, as they come.' : 'Start a session of your agent and leave it open for kelve’s jobs: type /kelve-jobs in it, or tell it this.'}>
        <CopyLine words text={AS_THEY_COME} />
      </Opt>
      <Opt title="Put your skills in each agent’s skills folder" what="So they work even when kelve isn’t running.">
        <Toggle label="Put your skills in each agent’s skills folder" on={s.skillsFolder} onChange={(skillsFolder) => void set({ skillsFolder })} />
      </Opt>
      <Opt stack title="Connect another agent" what="Run this in your terminal.">
        <CopyLine text="kelve setup" />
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
      <p className="lede">Some of kelve’s jobs are done by a model of its own, on your key. It’s given only what each job needs, with secrets taken out.</p>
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
      <Opt stack title="A day’s use, at most" what="Past it, kelve’s own jobs wait until the next day.">
        <Segmented label="A day’s use, at most" options={m.dailyLimits.map((n) => ({ value: String(n), label: tokens(n) }))} value={String(m.dailyLimit)} onChange={(n) => void set({ dailyLimit: Number(n) })} />
      </Opt>
      {said && <p className="warn" role="alert">{said}</p>}
    </>
  )
}

/** What kelve starting the person's agent for checks means, as it stands. */
function startsWhat(s: AgentSettings): string {
  if (!s.checkRuns) return 'Off, so skill checks and comparisons don’t run. kelve never starts your agent for anything else.'
  if (s.checkRunsCant) return s.checkRunsCant
  return `kelve starts ${s.checkRuns} for each run of a skill check or a comparison, inside its own sandbox, on your plan. Never for anything else.`
}

function ChecksSection({ example }: { example?: boolean }) {
  const { s, set, said } = useAgentSettings(example)
  if (!s) return null
  const when = CHECKS.find((c) => c.value === s.checks) ?? CHECKS[0]
  return (
    <>
      <p className="lede">A check redoes a past task with and without part of a skill.</p>
      <Opt title="Let kelve start your agent for checks" what={startsWhat(s)}>
        <Toggle label="Let kelve start your agent for checks" on={!!s.checkRuns} onChange={(checkRuns) => void set({ checkRuns })} />
      </Opt>
      {s.checkRuns && s.checkNeeds && (
        <Opt stack title="Checks are waiting for you" what={<>{s.checkNeeds.what} {s.checkNeeds.lead} <code className="say-cmd">{s.checkNeeds.command}</code> {s.checkNeeds.after}</>}>
          <CopyLine text={s.checkNeeds.command} />
        </Opt>
      )}
      {s.checkRuns && s.checkModels.length > 0 && (
        <Opt stack title="Check with" what="A cheaper model makes checks quicker and lighter on your plan, and a part that changes what it does usually changes what the others do too. A verified score is offered on the model your parts hold on.">
          <Segmented label="Check with" options={s.checkModels} value={s.checkModel} onChange={(checkModel) => void set({ checkModel })} />
        </Opt>
      )}
      <Opt stack title="When to run checks" what={when.what}>
        <Segmented label="When to run checks" options={CHECKS} value={s.checks} onChange={(checks) => void set({ checks })} />
      </Opt>
      {s.checks !== 'never' && (
        <Opt title="Runs a week, at most" what={`About ${partsIn(s.checksAWeek)} a week at most, as a check takes up to ${RUNS_A_PART} runs. ${s.checksThisWeek} of ${s.checksAWeek} used this week.`}>
          <Segmented
            label="Runs a week, at most"
            options={['40', '100', '200'].map((n) => ({ value: n, label: n }))}
            value={String(s.checksAWeek)}
            onChange={(n) => void set({ checksAWeek: Number(n) })}
          />
        </Opt>
      )}
      {s.checkToken && (
        <Opt title="Claude Code’s token for check runs" what={<>Kept sealed, from <code className="say-cmd">claude setup-token</code>, and used only for checks that run apart from your own set-up.</>}>
          <Btn size="small" onClick={() => void set({ checkToken: '' })}>Forget it</Btn>
        </Opt>
      )}
      {said && <p className="warn" role="alert">{said}</p>}
    </>
  )
}

/** The person's settings as kelve keeps them, and a way to change them. */
function useSettings(example?: boolean) {
  const loaded = useLoad<Settings>(example ? null : '/api/settings', ['settings'])
  const [s, setS] = useState<Partial<Settings>>(example ? { textSize: 'medium', codeSize: 'medium', highlighting: 'quiet', shareCounts: true, countsOff: null } : {})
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
  const { s, set, said } = useSettings(example)
  const counts = useLoad<CountsView>(example ? null : '/api/counts', ['settings'])
  const problems = useLoad<Problem[]>(example ? null : '/api/problems', ['settings'])
  const [open, setOpen] = useState(false)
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
        <li><b>Your agent</b> gets your work, with secrets taken out.</li>
        <li><b>kelve.ai</b> gets your skills only for a verified run you ask for, a score only if you share it, and your page if you publish it.</li>
        <li><b>No one else</b> gets anything.</li>
      </ul>
      <p className="slinks">
        Read <a className="go" href="https://kelve.ai/privacy" target="_blank" rel="noopener">the privacy policy</a> and{' '}
        <a className="go" href="https://kelve.ai/terms" target="_blank" rel="noopener">the terms</a>.
      </p>
      <Opt
        title="Share anonymous counts"
        what={
          <>
            {s.countsOff ? `${s.countsOff === 'DO_NOT_TRACK' ? 'DO_NOT_TRACK is set' : 'KELVE_TELEMETRY is off'}, so nothing is sent.` : 'Numbers only, once a week. Never your work or your skills.'}
            {counts.data && (
              <>
                <button type="button" className="btn btn-g btn-sm sreport-b" aria-expanded={open} onClick={() => setOpen(!open)}>See what it sends</button>
                {open && <pre className="sreport">{counts.data.thisWeek}</pre>}
              </>
            )}
          </>
        }
      >
        <Toggle label="Share anonymous counts" on={!!s.shareCounts && !s.countsOff} disabled={!!s.countsOff} onChange={(shareCounts) => void set({ shareCounts, hintSeen: 'counts' })} />
      </Opt>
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
      <Opt title="Delete everything" what={sure ? 'It can’t be undone. Your skills stay.' : 'Everything kelve keeps. Your skills stay.'}>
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

/** A section of settings, but the account's. */
export function SettingsSection({ section, example }: { section: Exclude<Section, 'account'>; example?: boolean }) {
  switch (section) {
    case 'agent':
      return <AgentSection example={example} />
    case 'model':
      return <ModelSection example={example} />
    case 'checks':
      return <ChecksSection example={example} />
    case 'reading':
      return <ReadingSection example={example} />
    case 'privacy':
      return <PrivacySection example={example} />
    case 'about':
      return <AboutSection example={example} />
  }
}
