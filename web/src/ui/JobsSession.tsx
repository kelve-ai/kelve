// kelve's jobs session, in one line (board JobsSessionLine): under the
// agent's name on home, what the session is doing now, that it's ready for
// the next job, or, with jobs waiting and none doing them, the command that
// starts one, with Copy. In the first run, the same as a step: start your
// agent on kelve's jobs, ticking over as soon as kelve sees the session.
// When a check had to run Claude Code apart from the person's own set-up,
// in a temporary home, and it couldn't sign in there, both ask, once, for a
// token from `claude setup-token`, which kelve keeps sealed for those runs.
// When the agent's own command line isn't signed in, a check waits, and the
// line says so, with the command that signs it in to copy. And from the
// moment a check is stopped till its runs are gone, it says it's stopping.

import { useEffect, useState } from 'react'
import { ApiError, changed, post } from '../api/client'
import type { AgentKind, CheckNeeds, JobDone, JobsSession, KelveChecking, Settings } from '../api/types'
import { AS_THEY_COME } from '../agentNow'
import { NOT_A_LOGIN } from './kit'
import { useLoad } from '../useLoad'
import { agentName } from '../words'

/** The person's agent, as it's named in a line: "Claude Code". */
const NAMED: Record<AgentKind, string> = { claudeCode: 'Claude Code', codex: 'Codex', cursor: 'Cursor', gemini: 'Gemini CLI', other: 'your agent' }

/** How to start a jobs session in the person's agent: Claude Code's command,
 *  or the words for any other. */
export function startCommand(agent: AgentKind | undefined): { lead: string; command: string } {
  const a = agent ?? 'claudeCode'
  if (a === 'claudeCode') return { lead: 'In a new Claude Code session, type', command: '/kelve-jobs' }
  if (a === 'other') return { lead: 'In a new session of your agent, say', command: AS_THEY_COME }
  return { lead: `In a new ${NAMED[a]} session, say`, command: AS_THEY_COME }
}

/** kelve's jobs session, as it is now, asked again now and then while it's
 *  there: what it's doing changes as it goes. `mock` stands in for it in the
 *  example. */
export function useJobsSession(mock?: JobsSession | null): JobsSession | null {
  const loaded = useLoad<JobsSession>(mock !== undefined ? null : '/api/jobs-session', ['agent', 'asks', 'skills', 'debriefs'])
  const { reload } = loaded
  const active = !!loaded.data?.active
  useEffect(() => {
    if (mock !== undefined) return
    const t = window.setInterval(reload, active ? 8_000 : 20_000)
    return () => window.clearInterval(t)
  }, [mock, active, reload])
  return mock !== undefined ? mock : (loaded.data ?? null)
}

/** The person's agent, from settings: which command starts a jobs session. */
export function useAgentKind(example?: boolean): AgentKind | undefined {
  const s = useLoad<Settings>(example ? null : '/api/settings', ['settings'])
  return example ? 'claudeCode' : s.data?.agent
}

/** Copy, for a command written beside it. */
export function CopyIt({ command }: { command: string }) {
  const [copied, setCopied] = useState(false)
  useEffect(() => {
    if (!copied) return
    const t = window.setTimeout(() => setCopied(false), 1800)
    return () => window.clearTimeout(t)
  }, [copied])
  const copy = () => {
    void navigator.clipboard?.writeText(command).then(() => setCopied(true), () => setCopied(true))
  }
  return (
    <button type="button" className="js-copy" onClick={copy} aria-label={`Copy ${command}`}>
      <span aria-live="polite">{copied ? 'Copied' : 'Copy'}</span>
    </button>
  )
}

/** A command to give the agent, as writing, with Copy beside it. */
export function Copyable({ command }: { command: string }) {
  return (
    <>
      <code className="js-cmd">{command}</code>
      <CopyIt command={command} />
    </>
  )
}

/**
 * What a check waits for the person to do, as a sentence with its command
 * in it, and Copy after: "Run `claude` in a terminal and sign in, then
 * check again."
 */
export function ToDo({ needs }: { needs: CheckNeeds }) {
  return (
    <>
      {needs.lead} <code className="js-cmd">{needs.command}</code> {needs.after} <CopyIt command={needs.command} />
    </>
  )
}

/**
 * A check had to run Claude Code apart from the person's own set-up, and it
 * couldn't sign in there, so kelve asks, once, for a token from
 * `claude setup-token`: pasted as writing in the line, kept sealed, used
 * only for checks that run apart. Never an API key.
 */
export function SignIn() {
  const [token, setToken] = useState('')
  const [said, setSaid] = useState('')
  const keep = async () => {
    if (!token.trim()) return
    try {
      await post('/api/settings/agent', { checkToken: token.trim() })
      setToken('')
      changed('agent')
    } catch (e) {
      setSaid(e instanceof ApiError ? e.message : 'Something went wrong. Try again in a moment.')
    }
  }
  return (
    <div className="js-sign" role="group" aria-label="A token for check runs">
      <p className="js-st">A check has to run Claude Code apart from your own set-up this time, and it couldn’t sign in there. Run <code className="js-cmd">claude setup-token</code> in a terminal, and paste the token it gives here.</p>
      <input
        className="js-token"
        type="text"
        value={token}
        placeholder="Paste the token"
        aria-label="Token from claude setup-token"
        onChange={(e) => setToken(e.target.value)}
        onKeyDown={(e) => e.key === 'Enter' && void keep()}
        {...NOT_A_LOGIN}
      />
      <p className="js-st fine">kelve keeps it sealed, and uses it only for checks that run apart. Forget it in Settings, under Skill checks.</p>
      {said && <p className="js-st warn" role="alert">{said}</p>}
    </div>
  )
}

/** What the jobs session is doing, with how far a check's runs have got: "Checking “Walk folders with walkdir” on past work, 2 of 4 runs done". */
const doing = (now: JobDone) => (now.progress ? `${now.about}, ${now.progress.done} of ${now.progress.of} runs done` : now.about)

/** A check kelve is running itself, its runs done so far: "kelve is checking “Walk folders with walkdir” on past work, 1 of 2 runs done"; or, stopped and its runs still ending, "Stopping the runs". */
const checkingSaid = (c: KelveChecking) => (c.stopping ? c.about : `kelve is ${c.about.charAt(0).toLowerCase()}${c.about.slice(1)}, ${c.progress.done} of ${c.progress.of} runs done`)

/** That line, on its own: kelve, not an agent, is doing it. */
function Checking({ checking }: { checking: KelveChecking }) {
  return <span className="js-line" role="status"><i className="js-sq work" aria-hidden="true" /><span className="js-t">{checkingSaid(checking)}</span></span>
}

/** A clock time, as the line says when it last heard: "11:40". */
const clock = (at: string) => new Date(at).toLocaleTimeString('en-GB', { hour: '2-digit', minute: '2-digit' })

/**
 * The line under the agent's name on home: what the jobs session is doing,
 * that it's ready, or, with jobs waiting and none doing them, how to start
 * one, on a line of its own. Nothing with nothing waiting and no session.
 */
export function JobsLine({ session, agent }: { session: JobsSession | null; agent: AgentKind | undefined }) {
  if (!session) return null
  if (session.checkSignIn) return <SignIn />
  // A check waits for the person: what's wrong, then what to do, with Copy.
  if (session.checkNeeds) {
    return (
      <>
        <span className="js-line" role="status"><i className="js-sq wait" aria-hidden="true" /><span className="js-t">{session.checkNeeds.what}</span></span>
        <span className="js-line sub"><span className="js-t">{session.checkNeeds.lead} <code className="js-cmd">{session.checkNeeds.command}</code> {session.checkNeeds.after}</span> <span className="js-c"><CopyIt command={session.checkNeeds.command} /></span></span>
      </>
    )
  }
  const checking = session.checking && <Checking checking={session.checking} />
  if (session.active) {
    if (session.now) {
      return (
        <>
          {checking}
          <span className="js-line" role="status"><i className="js-sq work" aria-hidden="true" /><span className="js-t">{doing(session.now)}</span></span>
        </>
      )
    }
    return checking || <span className="js-line" role="status"><i className="js-sq ready" aria-hidden="true" /><span className="js-t">Ready for the next job</span></span>
  }
  if (session.waiting <= 0) return checking || null
  const waits = session.waits ?? 'its jobs wait'
  // One that was there and went quiet says when kelve last heard from it.
  const quiet = session.agent && session.lastSeen
  const first = quiet
    ? `${agentName(session.agent)} went quiet at ${clock(session.lastSeen!)}, so ${waits}.`
    : `Nothing is doing kelve’s jobs, so ${waits}.`
  const { lead, command } = startCommand(agent)
  return (
    <>
      {checking}
      <span className="js-line" role="status"><i className="js-sq wait" aria-hidden="true" /><span className="js-t">{first}</span></span>
      <span className="js-line sub"><span className="js-t">{lead}</span> <span className="js-c"><Copyable command={command} /></span></span>
    </>
  )
}

/**
 * The first run's jobs step (board LoopFirstRun), under the part the first
 * answer made: what a check needs, the command, and waiting for it, which
 * ticks over as soon as kelve sees the session; then what it's doing.
 */
export function JobsStep({ session, agent }: { session: JobsSession | null; agent: AgentKind | undefined }) {
  const { lead, command } = startCommand(agent)
  if (session?.checkSignIn) {
    return (
      <div className="js-step">
        <SignIn />
      </div>
    )
  }
  if (session?.checkNeeds) {
    return (
      <div className="js-step">
        <p className="js-st" role="status"><i className="js-dot waiting" aria-hidden="true" />{session.checkNeeds.what}</p>
        <p className="js-st"><ToDo needs={session.checkNeeds} /></p>
      </div>
    )
  }
  if (session?.active) {
    return (
      <div className="js-step on" role="status">
        <p className="js-st"><i className="js-dot holds" aria-hidden="true" /><b>{agentName(session.agent)} is doing kelve’s jobs</b>{session.model && <span className="js-model">{session.model}</span>}</p>
        <p className="js-st"><i className="js-dot checking" aria-hidden="true" />{session.now ? `${doing(session.now)}.` : session.checking ? `${checkingSaid(session.checking)}.` : 'It checks your part as soon as it’s ready, with your answer and without.'}</p>
      </div>
    )
  }
  return (
    <div className="js-step">
      <p className="js-st lede">kelve checks it by redoing past work with your answer and without. That needs one session of your agent for kelve’s jobs.</p>
      <p className="js-st">{lead} <Copyable command={command} /></p>
      <p className="js-st" role="status"><i className="js-dot waiting" aria-hidden="true" />Waiting for it to start</p>
    </div>
  )
}
