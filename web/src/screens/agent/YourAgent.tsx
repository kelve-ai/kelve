// Your agent (boards PathOne, FollowedLine and GrowTakeDown): its character
// and name, with the brush to change how it looks, and its page's address
// under the name once it has one, or an offer to give it one; what it knows,
// and what it followed of that this week; then the path to proof, which is the
// page: what you teach, what changes what it does, Fits you's picks in step 3
// and the latest score in step 4, so nothing is counted twice. Then what else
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

/** The page's address under the agent's name, or the offer of one: chosen in place. */
function Address({ h, knows, reload, example }: { h: HostedView; knows: number; reload: () => void; example?: boolean }) {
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
  // Offered once it's learned something: before that there's nothing to show.
  if (knows === 0) return null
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
  const fits = p.fits
  const picking = first && (first.stage === 'pick' || first.stage === 'notShowing')
  // What's shown in a step counts it done: a verified score finishes the path.
  const done = first ? Math.max(first.done, latest?.verified ? 4 : 0, fits && fits.picked * 2 > fits.of ? 3 : 0) : 0
  return (
    <div className="you-agent">
      <section className="ya-top" aria-label="Your agent">
        <Character size={240} look={c.look} made={madeOf(c.made)} label={c.name} />
        <div className="ya-name">
          <div className="ya-title">
            <h1>{c.name}</h1>
            <Btn icon href={hrefOf('agent/look', example)} label="Change how it looks">{BRUSH}</Btn>
          </div>
          {h && <Address h={h} knows={total} reload={hosted.reload} example={example} />}
          <p className="ya-big">
            {total === 0
              ? 'So far it’s a standard agent. Teach it something in a debrief, and it isn’t.'
              : `It knows ${total === 1 ? '1 thing' : `${total} things`} a standard agent was never told.`}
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
            <p>{first.taught === 0
              ? 'Each thing you teach is tried on your past tasks.'
              : `${first.works} of them ${first.works === 1 ? 'works' : 'work'}${first.held > 0 && first.held < first.works ? `: ${first.works - first.held} on your past tasks, ${first.held} in your own work` : first.held > 0 ? ', in your own work' : ''}${first.checking ? `, and ${first.checking} ${first.checking === 1 ? 'is' : 'are'} being checked` : ''}.`}</p>
          </PathStep>
          <PathStep
            n={3}
            done={done}
            title="Fits you"
            action={picking && !fits ? <Btn kind="primary" href={hrefOf('agent/fits', example)}>Try Fits you</Btn> : fits || p.fitsOpen ? <a className="ya-q" href={hrefOf('agent/fits', example)}>{p.fitsReady > 0 ? (p.fitsReady === 1 ? 'A pick is waiting' : `${p.fitsReady} picks are waiting`) : 'Try it again'}</a> : undefined}
          >
            {fits ? (
              <>
                <p>You picked yours in {fits.picked} of {fits.of}, on your own past work.</p>
                <div className="ya-tally" role="img" aria-label={`You picked your agent in ${fits.picked} of ${fits.of} blind tests`}>
                  {fits.tests.map((t, i) => <span key={i} className={t ? 'yes' : 'no'} />)}
                </div>
              </>
            ) : (
              <p>It redoes some of your past tasks, with your skills and without. You pick the one you’d keep, not knowing which is which.</p>
            )}
          </PathStep>
          <PathStep
            n={4}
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
              <p className="ya-sc-even">Your own checks say it’s working{fits ? `: you picked it in ${fits.picked} of ${fits.of}` : ''}. Teach it more, and try again on the next model.</p>
            )}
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

      {/* Before a first kind of work is chosen, Fits you has no step to sit in. */}
      {!first && (p.fits || p.fitsOpen) && (
        <section className="ya-fits" aria-labelledby="fits">
          <div>
            <h2 id="fits">Fits you</h2>
            <p>{p.fits ? <>You picked your agent in <strong>{p.fits.picked} of {p.fits.of}</strong> blind tests on your past work.</> : 'It redoes some of your past tasks, with your skills and without. You pick the one you’d keep, not knowing which is which.'}</p>
            <p className="ya-go"><a className="ya-q" href={hrefOf('agent/fits', example)}>{p.fitsReady > 0 ? (p.fitsReady === 1 ? 'A pick is waiting' : `${p.fitsReady} picks are waiting`) : 'Pick between two results'}</a></p>
          </div>
          {p.fits && (
            <div className="ya-tests" role="img" aria-label={`You picked your agent in ${p.fits.picked} of ${p.fits.of} blind tests`} style={{ gridTemplateColumns: `repeat(${p.fits.tests.length}, minmax(0, 1fr))` }}>
              {p.fits.tests.map((t, i) => <span key={i} className={t ? 'yes' : 'no'} />)}
            </div>
          )}
        </section>
      )}

      <YourPage example={example} onChange={() => { hosted.reload(); scores.reload() }} />
    </div>
  )
}
