// Your agent (boards PathOne, FollowedLine and GrowTakeDown): its character
// and name, with the brush to change how it looks, and its page's address
// under the name once it has one; what it knows, as its checks found it, and
// what it followed of that this week; then the path to proof, in three steps:
// what you teach, what its checks found it changes, and the latest score,
// with the offer of a page once there's a score to show on it. Then what else
// it knows, and every score with whether it's shared (hosted/YourPage).

import { useEffect, useState, type ReactNode } from 'react'
import type { HandleView, HostedView, ScoreView, YourAgentView } from '../../api/types'
import { EXAMPLE_AGENT } from '../../example/agent'
import { Loading } from '../../Loader'
import { hrefOf } from '../../routes'
import { Character } from '../../ui/Character'
import { Btn, useToast } from '../../ui/kit'
import { KEY_ORDER, PART_WORDS } from '../../ui/partWords'
import { madeOf } from '../../ui/pixels'
import { useLoad } from '../../useLoad'
import { SignInSheet, Squares, monthOf, saidOf, scoreLine, send, shortLink, useHosted } from '../hosted/common'
import { AddressInPlace, addressOf } from '../hosted/Run'
import { YourPage } from '../hosted/YourPage'
import { useAgentLoad } from './looks'

/** The squares' key, drawn once: a square and its word for each state the squares show. */
function SquaresKey({ shown }: { shown: Set<string> }) {
  return (
    <ul className="ya-key" aria-label="What the squares mean">
      {KEY_ORDER.filter((k) => shown.has(k)).map((k) => <li key={k}><i className={`psq ${k}`} aria-hidden="true" />{PART_WORDS[k]}</li>)}
    </ul>
  )
}

const BRUSH = (
  <svg width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true">
    <path d="M18.4 2.6a2 2 0 0 1 2.9 2.9L11 15.8 8 16l.2-3 10.2-10.4Z" />
    <path d="M7 17c-2 0-3.5 1.4-3.5 3.5H7a3 3 0 0 0 0-6" />
  </svg>
)

const CHEV = (
  <svg className="chev" width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true">
    <path d="M9 6l6 6-6 6" />
  </svg>
)

/** How many things, in words. */
const things = (n: number) => (n === 1 ? '1 thing' : `${n} things`)

/** What it knows, as its checks found it: a standard agent does anything that changed nothing anyway. */
function knowsLine(parts: string[]): string {
  const total = parts.length
  if (total === 0) return 'So far it’s a standard agent. Teach it something in a debrief, and it isn’t.'
  const none = parts.filter((x) => x === 'noDifference' || x === 'failed').length
  if (none === 0) return `It knows ${things(total)} a standard agent was never told.`
  const works = parts.filter((x) => x === 'works' || x === 'held').length
  if (none === total) return total === 1 ? 'You taught it 1 thing, and its check found it changes nothing: a standard agent does it anyway.' : `You taught it ${things(total)}, and checks found none of them change what it does: a standard agent does them anyway.`
  return `You taught it ${things(total)}. Checks found ${works} ${works === 1 ? 'changes' : 'change'} what it does, and ${none} changed nothing.`
}

/** What its checks found of what you taught it in one kind of work. */
function changesLine(parts: string[]): string {
  const count = (...of: string[]) => parts.filter((x) => of.includes(x)).length
  const onPast = count('works')
  const held = count('held')
  const none = count('noDifference', 'failed')
  const checking = count('checking', 'waiting')
  const unchecked = count('notChecked')
  const said: string[] = []
  if (onPast > 0) said.push(`${onPast} ${onPast === 1 ? 'changes' : 'change'} what it does on your past tasks`)
  if (held > 0) said.push(`${held} held in your own work`)
  if (checking > 0) said.push(`${checking} ${checking === 1 ? 'is' : 'are'} being checked`)
  if (unchecked > 0) said.push(`${unchecked} ${unchecked === 1 ? 'isn’t' : 'aren’t'} checked yet`)
  if (none > 0) said.push(`${none} changed nothing`)
  const line = said.join(', ').replace(/, ([^,]*)$/, ', and $1')
  const anyway = none === 0 ? '' : ` A standard agent does ${none === 1 ? 'that one' : 'those'} anyway. A part with an example of what to do usually holds.`
  return `${line.charAt(0).toUpperCase()}${line.slice(1)}.${anyway}`
}

/** A step on the way to proof. */
function PathStep({ n, done, title, action, children }: { n: number; done: number; title: string; action?: ReactNode; children: ReactNode }) {
  const state = n <= done ? 'done' : n === done + 1 ? 'now' : 'later'
  return (
    <div className={`ya-step ${state}`}>
      <span className="n" aria-hidden="true">{n}</span>
      <div>
        <h3>{title}</h3>
        {children}
      </div>
      {action}
    </div>
  )
}

/**
 * The page's address under the agent's name, once it has one; or, with
 * `offer`, at the score's step, the offer of one, chosen in place.
 */
function Address({ h, offer, reload, example }: { h: HostedView; offer?: boolean; reload: () => void; example?: boolean }) {
  const [open, setOpen] = useState(false)
  const [signing, setSigning] = useState(false)
  const [typed, setTyped] = useState<string | null>(null)
  const [check, setCheck] = useState<HandleView | null>(null)
  const [said, setSaid] = useState<string>()
  const [toast, say] = useToast()
  const agent = useAgentLoad<YourAgentView>('/api/your-agent', example ? EXAMPLE_AGENT : undefined, ['settings'])
  const value = typed ?? addressOf(agent.data?.character.name ?? 'Sam’s agent')
  useEffect(() => {
    if (!open || !value.trim()) return
    let gone = false
    const t = window.setTimeout(() => {
      send<HandleView>('/api/hosted/handle/check', { handle: value }).then((c) => !gone && setCheck(c), (e: Error) => !gone && setSaid(e.message))
    }, 250)
    return () => {
      gone = true
      window.clearTimeout(t)
    }
  }, [open, value])
  const give = async () => {
    try {
      await send<HostedView>('/api/hosted/handle', { handle: value })
      await send<HostedView>('/api/hosted/page', { public: true })
      setOpen(false)
      reload()
      say('Shared at kelve.ai/@' + value.trim().toLowerCase())
    } catch (e) {
      setSaid((e as Error).message)
    }
  }
  if (offer && h.handle) return null
  if (h.handle && h.page && h.public) {
    const copy = () => void navigator.clipboard?.writeText(h.page ?? '').then(() => say('Link copied'), () => {})
    return (
      <p className="ya-addr">
        <span className="mono">{shortLink(h.page)}</span>
        <button type="button" className="ya-q" onClick={copy}>Copy</button>
        <a className="ya-q" href={h.page} target="_blank" rel="noreferrer">See it as others do</a>
        <a className="ya-q" href={hrefOf('agent/address', example)}>Change</a>
        {toast}
      </p>
    )
  }
  if (!h.available) return null
  // Taken down: it keeps its address, so sharing again is one step.
  if (h.handle && !h.public) {
    const again = () =>
      send<HostedView>('/api/hosted/page', { public: true }).then(
        () => {
          reload()
          say(`Shared at kelve.ai/@${h.handle}.`)
        },
        (e: Error) => setSaid(e.message),
      )
    return (
      <p className="ya-addr">
        <button type="button" className="ya-give" onClick={() => void again()}>Share your page again</button>
        <span>at <span className="mono">kelve.ai/@{h.handle}</span></span>
        {said && <span className="hs-alert" role="alert">{said}</span>}
        {toast}
      </p>
    )
  }
  // Offered at the score's step, once there's a score to show on it.
  if (!offer) return null
  if (!open) {
    return (
      <p className="ya-addr">
        <button type="button" className="ya-give" onClick={() => (h.signedIn ? setOpen(true) : setSigning(true))}>Give your agent a page</button>
        <span>Only its name and look show there, and the scores you share.</span>
        {signing && <SignInSheet onClose={() => setSigning(false)} onDone={() => { setSigning(false); setOpen(true) }} />}
      </p>
    )
  }
  const fresh = check && check.handle === value.trim().replace(/^@/, '').toLowerCase()
  return (
    <div className="ya-addr open">
      <p><AddressInPlace value={value} onChange={setTyped} onDone={() => void give()} check={check} /></p>
      {said && <p className="hs-alert" role="alert">{said}</p>}
      <p>
        <Btn kind="primary" size="small" disabled={!(fresh && check.available)} onClick={() => void give()}>Share</Btn>
        <button type="button" className="ya-q" onClick={() => setOpen(false)}>Not now</button>
      </p>
      {toast}
    </div>
  )
}

export function YourAgent({ example }: { example?: boolean }) {
  const page = useAgentLoad<YourAgentView>('/api/your-agent', example ? EXAMPLE_AGENT : undefined, ['settings', 'skills', 'asks'])
  const hosted = useHosted()
  const h = hosted.data
  const scores = useLoad<ScoreView[]>(h?.signedIn ? '/api/hosted/scores' : null, ['settings'])
  const [showFollowed, setShowFollowed] = useState(false)
  const p = page.data
  if (!p) return <Loading error={page.error} />
  const c = p.character
  const total = p.knows.reduce((n, k) => n + k.parts.length, 0)
  const first = p.firstSkill
  const firstName = first ? (first.skill ?? first.work) : null
  const others = p.knows.filter((k) => k.name !== firstName)
  const rowOf = first ? p.knows.find((k) => k.name === firstName) : undefined
  const titleOf = (skill: string) => p.knows.find((k) => k.name === skill)?.title ?? skill
  const followed = p.followed.length
  const list = [...(scores.data ?? [])].sort((a, b) => b.at.localeCompare(a.at))
  const theirs = first ? list.filter((s) => s.kindName === first.label) : []
  const latest = theirs[0]
  // What's shown in a step counts it done: a verified score finishes the path.
  const done = first ? Math.max(first.done, latest?.verified ? 3 : 0) : 0
  const all = p.knows.flatMap((k) => k.parts)
  return (
    <div className="you-agent">
      <section className="ya-top" aria-label="Your agent">
        <Character size={240} look={c.look} made={madeOf(c.made)} label={c.name} />
        <div className="ya-name">
          <div className="ya-title">
            <h1>{c.name}</h1>
            <Btn icon href={hrefOf('agent/look', example)} label="Change how it looks">{BRUSH}</Btn>
          </div>
          {h && <Address h={h} reload={hosted.reload} example={example} />}
          <p className="ya-big">
            {knowsLine(all)}
            {followed > 0 && (
              <>
                {' It followed '}
                <button type="button" className="ya-fol" aria-expanded={showFollowed} onClick={() => setShowFollowed(!showFollowed)}>
                  {followed === total ? (followed === 1 ? 'it' : `all ${followed}`) : `${followed} of ${total === 1 ? 'it' : 'them'}`} this week
                </button>
                .
              </>
            )}
          </p>
        </div>
      </section>

      {followed > 0 && (showFollowed || location.hash.includes('followed')) && (
        <section className="ya-followed" aria-labelledby="followed">
          <h2 id="followed">What it followed this week</h2>
          <div className="ya-frows">
            {p.followed.map((f) => (
              <a key={`${f.skill}#${f.heading}`} className="ya-frow" href={hrefOf(`skills/${encodeURIComponent(f.skill)}`, example)}>
                <b>{f.heading}</b>
                <small>In {f.works.join(', ')}</small>
                <em>{titleOf(f.skill)}</em>
              </a>
            ))}
          </div>
        </section>
      )}

      {first ? (
        <section className="ya-path" aria-labelledby="better">
          <div className="ya-path-h">
            <h2 id="better">Better at {first.label}</h2>
            <a className="fs-q" href={hrefOf('agent/first', example)}>Change this</a>
          </div>
          <PathStep n={1} done={done} title="You teach it">
            <p>{first.taught === 0 ? `Nothing about ${first.label} yet. It comes from your debriefs.` : `${first.taught === 1 ? '1 thing' : `${first.taught} things`} about ${first.label}, in your own words, from your debriefs.`}</p>
            {rowOf && rowOf.parts.length > 0 && <span className="psqs">{rowOf.parts.map((x, i) => <i key={i} className={`psq ${x}`} role="img" aria-label={PART_WORDS[x]} title={PART_WORDS[x]} />)}</span>}
          </PathStep>
          <PathStep n={2} done={done} title="It changes what it does">
            <p>{first.taught === 0 ? 'Each thing you teach is checked on your past tasks.' : changesLine(rowOf?.parts ?? [])}</p>
          </PathStep>
          <PathStep
            n={3}
            done={done}
            title="It beats a standard agent"
            action={latest ? <a className="ya-q" href={hrefOf('agent/score/new', example)}>Run it again</a> : first.stage === 'score' ? <Btn kind="primary" href={hrefOf('agent/score/new', example)}>Get a verified score</Btn> : undefined}
          >
            {latest ? (
              <a className="ya-sc" href={hrefOf(`agent/score/${encodeURIComponent(latest.run)}`, example)}>
                <span className="says">{scoreLine(latest)}</span>
                <Squares squares={latest.squares} small label={saidOf(latest.squares)} />
                <span className="meta">{latest.modelName}, {monthOf(latest.at)}.{latest.shown && h?.page ? ` Shared at ${shortLink(h.page)}.` : ' Private.'}</span>
              </a>
            ) : (
              <p>{!first.hasTasks
                ? `There are no verified tasks for ${first.label} yet, so your own picks are the proof.`
                : first.stage === 'score'
                  ? 'You keep picking yours. Now test it on tasks nobody has seen.'
                  : 'A verified score on tasks nobody has seen, to show anyone. Worth it once you keep picking yours.'}</p>
            )}
            {latest && !latest.verified && latest.judgeCounted && (
              <p className="ya-sc-even">Your own checks say it’s working. Teach it more, and try again on the next model.</p>
            )}
            {latest && h && <Address h={h} offer reload={hosted.reload} example={example} />}
          </PathStep>
        </section>
      ) : (
        <section className="ya-path" aria-label="What it gets better at">
          <div className="ya-path-h">
            <h2>What should it get better at first?</h2>
            <a className="fs-q" href={hrefOf('agent/first', example)}>Pick one</a>
          </div>
        </section>
      )}

      <section className="ya-knows" aria-labelledby="knows">
        <h2 id="knows">{first ? 'What else it knows' : 'What it knows'}</h2>
        {others.length === 0 ? (
          <p className="ya-line">{first ? 'What you teach about anything else still goes in a skill, and your agent still uses it.' : 'Nothing yet. It comes from each debrief you go through.'}</p>
        ) : (
          <>
            <SquaresKey shown={new Set(others.flatMap((k) => k.parts))} />
            <div className="ya-rows">
              {others.map((k) => {
                const works = k.parts.filter((x) => x === 'works').length
                return (
                  <a key={k.name} className="ya-row" href={hrefOf(`skills/${encodeURIComponent(k.name)}`, example)} aria-label={`${k.title}, ${k.parts.length} ${k.parts.length === 1 ? 'part' : 'parts'}, ${works} ${works === 1 ? 'works' : 'work'}`}>
                    <span className={k.kind === 'project' ? 'mono' : undefined}>{k.title}</span>
                    <span className="psqs">
                      {k.parts.map((x, i) => <i key={i} className={`psq ${x}`} role="img" aria-label={PART_WORDS[x]} title={PART_WORDS[x]} />)}
                    </span>
                    {CHEV}
                  </a>
                )
              })}
            </div>
          </>
        )}
      </section>

      <YourPage example={example} onChange={() => { hosted.reload(); scores.reload() }} />
    </div>
  )
}
