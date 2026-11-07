// Your agent (boards YourAgent and FirstSkillAgent): its character and name,
// with the brush to change how it looks; how far what it's getting better at
// has come; what else it knows, a square for each part of each skill,
// coloured by what its checks found; Fits you, with the way to pick between
// two results (Fits.tsx); and its page on kelve.ai, or a verified score to get
// one (hosted/YourPage).

import type { ReactNode } from 'react'
import type { PartCheck, YourAgentView } from '../../api/types'
import { EXAMPLE_AGENT } from '../../example/agent'
import { Loading } from '../../Loader'
import { hrefOf } from '../../routes'
import { Character } from '../../ui/Character'
import { Btn, TextLink } from '../../ui/kit'
import { madeOf } from '../../ui/pixels'
import { YourPage } from '../hosted/YourPage'
import { useAgentLoad } from './looks'

/** What each square says, read aloud and on hover. */
const SAYS: Record<PartCheck, string> = {
  works: 'Works',
  failed: 'Failed',
  waiting: 'Waiting for your agent',
  checking: 'Checking now',
  noDifference: 'Makes no difference',
  notChecked: 'Not checked yet',
  held: 'Held in your work',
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

export function YourAgent({ example }: { example?: boolean }) {
  const page = useAgentLoad<YourAgentView>('/api/your-agent', example ? EXAMPLE_AGENT : undefined, ['settings', 'skills', 'asks'])
  const p = page.data
  if (!p) return <Loading error={page.error} />
  const c = p.character
  const total = p.knows.reduce((n, k) => n + k.parts.length, 0)
  const first = p.firstSkill
  const firstName = first ? (first.skill ?? first.work) : null
  const others = p.knows.filter((k) => k.name !== firstName)
  const rowOf = first ? p.knows.find((k) => k.name === firstName) : undefined
  return (
    <div className="you-agent">
      <section className="ya-top" aria-label="Your agent">
        <Character size={240} look={c.look} made={madeOf(c.made)} label={c.name} />
        <div className="ya-name">
          <div className="ya-title">
            <h1>{c.name}</h1>
            <Btn icon href={hrefOf('agent/look', example)} label="Change how it looks">{BRUSH}</Btn>
          </div>
          <p className="ya-big">
            {total === 0
              ? 'So far it’s a standard agent. Teach it something in a debrief, and it isn’t.'
              : `It knows ${total === 1 ? '1 thing' : `${total} things`} a standard agent was never told.`}
          </p>
        </div>
      </section>

      {first ? (
        <section className="ya-path" aria-labelledby="better">
          <div className="ya-path-h">
            <h2 id="better">Better at {first.label}</h2>
            <a className="fs-q" href={hrefOf('agent/first', example)}>Change this</a>
          </div>
          <PathStep n={1} done={first.done} title="You teach it">
            <p>{first.taught === 0 ? `Nothing about ${first.label} yet. It comes from your debriefs.` : `${first.taught === 1 ? '1 thing' : `${first.taught} things`} about ${first.label}, in your own words, from your debriefs.`}</p>
            {rowOf && rowOf.parts.length > 0 && <span className="psqs" aria-hidden="true">{rowOf.parts.map((x, i) => <i key={i} className={`psq ${x}`} title={SAYS[x]} />)}</span>}
          </PathStep>
          <PathStep n={2} done={first.done} title="It changes what it does">
            <p>{first.taught === 0 ? 'Each thing you teach is tried on your past tasks. One that changes nothing can go.' : `${first.works} of them ${first.works === 1 ? 'does' : 'do'}, on your past tasks${first.checking ? `, and ${first.checking} ${first.checking === 1 ? 'is' : 'are'} being checked` : ''}. One that changes nothing can go.`}</p>
          </PathStep>
          <PathStep n={3} done={first.done} title="You pick it, blind" action={first.stage === 'pick' || first.stage === 'notShowing' ? <Btn kind="primary" href={hrefOf('agent/fits', example)}>Test it</Btn> : undefined}>
            <p>{first.of > 0 ? `You picked it in ${first.picked} of ${first.of}.` : 'It redoes some of your past tasks twice, with your skills and as a standard agent. You pick the one you’d keep, without knowing which is which.'}</p>
          </PathStep>
          <PathStep n={4} done={first.done} title="It beats a standard agent" action={first.stage === 'score' ? <Btn kind="primary" href={hrefOf('agent/score/new', example)}>Get a verified score</Btn> : first.run ? <Btn href={hrefOf(`agent/score/${encodeURIComponent(first.run)}`, example)}>See the score</Btn> : undefined}>
            <p>{!first.hasTasks
              ? `There are no verified scores for ${first.label} yet, so your own picks are the proof.`
              : first.tasks > 0
                ? `Better on ${first.better} of ${first.tasks} ${first.label} tasks.`
                : first.stage === 'noClear'
                  ? `No clear difference from a standard agent on these tasks. They test what any expert would agree on, not your own way of working${p.fits ? `: you picked your agent in ${p.fits.picked} of ${p.fits.of} blind tests` : ''}. Keep teaching, and try again when a new model comes out.`
                  : 'A verified score, on secret tasks, that you can show anyone. It’s worth trying once you’ve picked it on your own work.'}</p>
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
            <p className="ya-line">A square for each part: green works, green with a dot held in your work, orange failed, violet is being checked, hollow violet is waiting for your agent, grey makes no difference, hollow isn’t checked yet.</p>
            <div className="ya-rows">
              {others.map((k) => {
                const works = k.parts.filter((x) => x === 'works').length
                return (
                  <a key={k.name} className="ya-row" href={hrefOf(`skills/${encodeURIComponent(k.name)}`, example)} aria-label={`${k.title}, ${k.parts.length} ${k.parts.length === 1 ? 'part' : 'parts'}, ${works} ${works === 1 ? 'works' : 'work'}`}>
                    <span className={k.kind === 'project' ? 'mono' : undefined}>{k.title}</span>
                    <span className="psqs" aria-hidden="true">
                      {k.parts.map((x, i) => <i key={i} className={`psq ${x}`} title={SAYS[x]} />)}
                    </span>
                    {CHEV}
                  </a>
                )
              })}
            </div>
          </>
        )}
      </section>

      {(p.fits || p.fitsOpen) && (
        <section className="ya-fits" aria-labelledby="fits">
          <div>
            <h2 id="fits">Fits you</h2>
            {p.fits ? (
              <p>You picked your agent in <strong>{p.fits.picked} of {p.fits.of}</strong> blind tests on your past work.</p>
            ) : (
              <p>Is what you’ve taught it working? Your agent redoes some of your past work twice: with your skills, and as a standard agent. You pick the one you’d rather keep, without knowing which is which.</p>
            )}
            <p className="ya-go">
              {p.fitsReady > 0 && <>{p.fitsReady === 1 ? 'A pick is waiting for you. ' : `${p.fitsReady} picks are waiting for you. `}</>}
              <TextLink href={hrefOf('agent/fits', example)}>Pick between two results</TextLink>
            </p>
          </div>
          {p.fits && (
            <div className="ya-tests" role="img" aria-label={`You picked your agent in ${p.fits.picked} of ${p.fits.of} blind tests`} style={{ gridTemplateColumns: `repeat(${p.fits.tests.length}, minmax(0, 1fr))` }}>
              {p.fits.tests.map((t, i) => <span key={i} className={t ? 'yes' : 'no'} />)}
            </div>
          )}
        </section>
      )}

      <YourPage example={example} />
    </div>
  )
}
