// The stand-in agent's answers to kelve's agent loop: the debrief of work it
// handed over, research on a decision, an explanation of an idea, and parts
// for the person's skills from what they corrected, changed or sent, a past
// task redone with and without their skills, and a drawing for its look. It
// writes from what each job gives it, the way a person's agent would, with
// no model: on the ledger example's change, a debrief of that change, whose
// lines are the ones the change added; on anything else, a plainer one. The
// sandbox's agent (dev/example/agent.ts) and the tests' (web/e2e/agent.ts)
// both use it, so they read the same.

export type LoopJob = { material: Record<string, unknown> }

/** The text inside a fence, without its tags. */
function unfenced(text: unknown): string {
  const t = typeof text === 'string' ? text : ''
  const body = t.includes('\n') ? t.slice(t.indexOf('\n') + 1) : t
  return body.includes('\n') ? body.slice(0, body.lastIndexOf('\n')) : body
}

/** Each file of the change, with the runs of lines it added, as the job's change shows them. */
export function addedRuns(change: unknown): Map<string, Array<[number, number]>> {
  const runs = new Map<string, Array<[number, number]>>()
  let file = ''
  for (const line of unfenced(change).split('\n')) {
    const head = /^--- (\S+) \(/.exec(line)
    if (head) {
      file = head[1]
      runs.set(file, [])
      continue
    }
    const added = /^\s*(\d+) \+ /.exec(line)
    const list = runs.get(file)
    if (!added || !list) continue
    const n = Number(added[1])
    const last = list[list.length - 1]
    if (last && last[1] + 1 === n) last[1] = n
    else list.push([n, n])
  }
  return runs
}

/** A file's lines for a decision: its longest run the change added, at most 12 lines. */
function linesOf(runs: Map<string, Array<[number, number]>>, path: string): string | undefined {
  const list = runs.get(path)
  if (!list?.length) return undefined
  const [from, to] = [...list].sort((a, b) => b[1] - b[0] - (a[1] - a[0]))[0]
  return `${path} ${from}-${Math.min(to, from + 11)}`
}

type Decision = { path: string; title: string; from: string; could: string; restsOn: string; why: string; ask: string; draft: string; heading: string }

/** What the ledger example's change decided, file by file. */
const LEDGER: Decision[] = [
  {
    path: 'src/retry.rs',
    title: 'Wait a random time below a ceiling that doubles',
    from: 'its own call',
    could: 'wait the full ceiling each time; wait a fixed second',
    restsOn: 'Exponential backoff, Jitter',
    why: 'Clients that failed together would otherwise come back together, and knock the bank over again. A random wait spreads them out.',
    ask: 'How long should a retry wait before it tries again?',
    draft: 'A random time below a ceiling that doubles each try, so clients that failed together come back apart.',
    heading: 'Retries wait a random time',
  },
  {
    path: 'src/bank/breaker.rs',
    title: 'Stop calling the bank after five failures in a row',
    from: 'its own call',
    could: 'keep retrying every call; stop after any failure',
    restsOn: 'Circuit breaker',
    why: 'While the bank is down, every retry only adds to the queue. Letting one call through after a pause tells kelve when it is back.',
    ask: 'When should calls to a failing service stop for a while?',
    draft: 'After a few failures in a row: stop, then let one call through after a pause to see if it is back.',
    heading: 'Stop calling a service that keeps failing',
  },
  {
    path: 'src/idempotency.rs',
    title: "Claim a request's key before anything goes to the bank",
    from: 'its own call',
    could: 'check the key after the call; trust the shop not to send twice',
    restsOn: 'Idempotence, Advisory locks',
    why: 'Two copies of the same charge can arrive together. Whoever claims the key first goes to the bank; the other is told to ask again.',
    ask: 'When should a request take its lock: before the call, or after?',
    draft: 'Before anything leaves for the other side, so a second copy that arrives at once is told to ask again.',
    heading: 'Lock first, then call',
  },
]

/** The ideas the ledger's decisions rest on, in a line each. */
const IDEAS: Record<string, string> = {
  'Exponential backoff': 'waiting longer after each failure: twice as long each time, up to a ceiling.',
  Jitter: 'a random part in each wait, so clients that failed together try again apart.',
  'Circuit breaker': 'stopping calls to a service that keeps failing, then letting one through to test it.',
  Idempotence: 'doing something twice has the same effect as doing it once.',
  'Advisory locks': 'a lock a program names, and the database keeps.',
}

/** The person's skills the job gave, by name, with each first part's heading. */
function skillsGiven(skills: unknown): Array<{ name: string; heading: string }> {
  const out: Array<{ name: string; heading: string }> = []
  for (const m of String(skills ?? '').matchAll(/<skill name="([^"]+)">\n([\s\S]*?)\n<\/skill>/g)) {
    const heading = /^### (.+)$/m.exec(m[2])?.[1]
    if (heading) out.push({ name: m[1], heading: heading.trim() })
  }
  return out
}

/** The debrief of the work handed over, on the change's own lines. */
export function debrief(job: LoopJob) {
  const work = (job.material.work ?? {}) as { title?: string; files?: number }
  const runs = addedRuns(job.material.change)
  const ledger = LEDGER.filter((d) => linesOf(runs, d.path))
  const decisions: Decision[] = ledger.length
    ? ledger
    : [...runs.keys()]
        .filter((p) => linesOf(runs, p))
        .slice(0, 2)
        .map((path) => ({
          path,
          title: `Keep the change to ${path} in one place`,
          from: 'its own call',
          could: 'spread it across the files that use it',
          restsOn: 'Separation of concerns',
          why: 'Everything that changed for this lives together, so the next change to it is made in one place.',
          ask: 'Where should the code for one change live?',
          draft: 'Together, in one place, so the next change to it is made in one place too.',
          heading: 'One change, one place',
        }))
  const title = (work.title || 'The work handed over').slice(0, 100)
  // The first phrase about the code leads to it, inside the sentence: What
  // it did is at most three sentences, and kelve counts them.
  const lead = decisions[0] ? linesOf(runs, decisions[0].path)?.replace(' ', ':') : undefined
  const link = (words: string) => (lead ? `[${words}](${lead})` : words)
  const did = ledger.length
    ? `Calls to the bank that fail because the network dropped, or the bank was busy, ${link('now try again')}, waiting longer and by a random amount each time. While the bank is down, calls stop for a while. Every charge carries a key, so a retry can never charge twice.`
    : `${title}, as asked: the change is across ${work.files ?? runs.size} files, and ${link('each does only what was asked of it')}.`
  // Each later question, for the skill's pile: its question, and a draft of
  // the answer from the reason the agent gave.
  const blocks = decisions.map((d) =>
    [`### ${d.title}`, `- lines: ${linesOf(runs, d.path)}`, `- rests on: ${d.restsOn}`, `- ask: ${d.ask}`, `- draft: ${d.draft}`, `- heading: ${d.heading}`, '- section: How you like it', '', `${d.why} See [the lines](${linesOf(runs, d.path)?.replace(' ', ':')}).`].join('\n'),
  )
  const used = skillsGiven(job.material.skills).map((s) => `- ${s.name}: ${s.heading}: followed: it does what the part says.`)
  // How it went about it: the first decision's approach, in a line a person could argue with.
  const first = decisions[0]
  const at = first ? (linesOf(runs, first.path)?.replace(' ', ':') ?? `${first.path}:1`) : ''
  // What the person said while it worked: a correction makes the first question, in their words.
  const said = unfenced(job.material.said).split('\n').map((l) => l.replace(/^They said: /, '').trim()).find((l) => /^(no|nope|not that|wait|actually|use|don't|never)\b/i.test(l))
  const approach = first
    ? said
      ? [
          '### Do it the way you said',
          '- from: what you said',
          `- lines: ${linesOf(runs, first.path)}`,
          `- rests on: ${first.restsOn}`,
          '- ask: What should I do here next time?',
          `- draft: ${said.replace(/^(no|nope|not that|wait|actually)[,:.]?\s+/i, '').replace(/^./, (c) => c.toUpperCase())}`,
          '- heading: The way you said, every time',
          '- section: Watch out for',
          '',
          `I wrote [it my own way](${at}), and you stopped me and said: ${said}`,
        ].join('\n')
      : [
          `### Write ${first.path} by hand, with no new dependency`,
          `- lines: ${linesOf(runs, first.path)}`,
          `- rests on: ${first.restsOn}`,
          '- ask: When does a library earn its place over a little code by hand?',
          '- draft: By hand while it fits on a screen; a library once it would need more than that.',
          '- heading: Libraries or code by hand',
          '- section: How you like it',
          '',
          `I wrote it by hand: it's [a small amount of code](${at}), and the project adds no dependency it can do without. A library would bring its own ideas with it.`,
        ].join('\n')
    : ''
  const ideas = [...new Set(decisions.flatMap((d) => d.restsOn.split(', ')))].map(
    (i) => `- **${i}:** ${IDEAS[i] ?? 'what the change is built around.'}`,
  )
  const text = [
    '---',
    'kelve: debrief/1',
    `title: ${title}`,
    '---',
    '',
    '## What it did',
    '',
    did,
    '',
    ...(approach ? ['## How it went about it', '', approach, '', blocks.join('\n\n'), ''] : []),
    ...(used.length ? ['## What it used from your skills', '', used.join('\n'), ''] : []),
    '## What it rests on',
    '',
    ideas.join('\n'),
    '',
  ].join('\n')
  return { debrief: text }
}

/** Research on a decision, in its fixed shape. */
export function research(job: LoopJob) {
  const question = unfenced(job.material.question).trim()
  // Asked to write something for the person's skill: just that.
  if (/^(write|give me|draft)\b/i.test(question)) {
    return { research: ['#### What your agent wrote', '', '```rust', 'let next = {', '    let mut seen = state.lock().unwrap_or_else(|p| p.into_inner());', '    seen.take()', '}; // the guard ends here', 'send(next).await;', '```', ''].join('\n') }
  }
  const decision = /^### (.+)$/m.exec(unfenced(job.material.decision))?.[1] ?? 'the decision'
  return {
    research: [
      '#### What your agent found',
      '',
      `Keep it as it is: “${decision}” holds up. ${question ? 'On your question, the sources agree a retry only helps when the failure might pass.' : ''}`.trim(),
      '',
      '- **Keep it as it is**: nothing to change, but a little more code to read.',
      '- Retry every failure: simpler, but it retries what will never pass.',
      '',
      '**It suggests** keeping it as it is.',
      '',
      'Sources: [RFC 9110](https://www.rfc-editor.org/rfc/rfc9110), [AWS on backoff and jitter](https://aws.amazon.com/blogs/architecture/exponential-backoff-and-jitter/)',
      '',
    ].join('\n'),
  }
}

/** An explanation of an idea, from the change's own lines. */
export function explain(job: LoopJob) {
  const idea = String(job.material.idea ?? 'the idea')
  const line = unfenced(job.material.lines)
    .split('\n')
    .find((l) => /^\s*\d+\s{2}\S/.test(l))
    ?.replace(/^\s*\d+\s{2}/, '')
  const what = IDEAS[idea] ?? 'what this part of the change is built around.'
  return {
    explanation: [
      `**${idea}** is ${what}`,
      '',
      line ? `This change uses it here:\n\n\`\`\`\n${line}\n\`\`\`` : 'This change uses it in the lines it added.',
      '',
      `Without it, the code would work on a good day and fail on a bad one: ${idea.toLowerCase()} is what keeps a bad day from getting worse.`,
    ].join('\n'),
  }
}

/** A text's first sentence, with its full stop. */
function firstSentence(text: string) {
  const t = text.trim()
  const end = t.search(/[.!?](\s|$)/)
  return end < 0 ? t : t.slice(0, end + 1)
}

/** Parts for the person's skills, from what they showed they know: one, in the first skill given. */
export function learn(job: LoopJob) {
  const skills = (job.material.skills ?? []) as Array<{ name: string; markdown: string }>
  // What they taught stays in their words: only a heading and a place are asked for.
  const taught = (job.material.taught ?? []) as Array<{ key: string; words: string; skill: string }>
  if (taught.length) {
    return {
      additions: [], same: [], disagrees: [],
      taught: taught.map((t) => ({
        key: t.key,
        section: 'howYouLikeIt',
        heading: firstSentence(unfenced(t.words).split('\n')[0]).replace(/[*`]/g, '').replace(/\.$/, '').slice(0, 90) || 'What you taught',
        ...(t.skill === 'a new skill' ? { name: 'what-you-taught', description: 'What the person taught their agent. Use when this kind of work comes up.' } : {}),
      })),
    }
  }
  const skill = skills[0]
  const none = { additions: [], same: [], disagrees: [] }
  if (!skill) return none
  // As a good agent writes them, and as kelve holds them to be: the heading
  // is the rule, drawn from the person's words with their "No," taken off;
  // the body says why; the evidence is what they said.
  const said = /They said: (.+)/.exec(unfenced(job.material.said))?.[1]
  const rule = said ? firstSentence(said).replace(/^(?:no|nope|not that|wait|actually|hmm)[,:.]?\s+/i, '').replace(/\.$/, '') : ''
  const [heading, body, evidence] = said
      ? [rule.charAt(0).toUpperCase() + rule.slice(1), 'The agent had done it another way, and this is the way that holds for them: a default of theirs, not the model’s.', said.slice(0, 200)]
      : job.material.edit
        ? ['Keep limits as the person set them', 'They changed a limit the agent chose, after it handed over: theirs is the one that holds.', 'Their edit after the handover.']
        : ['', '', '']
  if (!heading) return none
  const has = unfenced(skill.markdown).split('\n').some((l) => l.trim().toLowerCase() === `### ${heading}`.toLowerCase())
  if (has) return { ...none, same: [{ skill: skill.name, part: heading, evidence }] }
  return {
    ...none,
    additions: [{ skill: skill.name, section: 'watchOutFor', heading: heading.slice(0, 90), ask: 'What should I do here next time?', body, evidence }],
  }
}

/** The answer to the one question under a part: an example in code, and the question when kelve had none. */
export function question(job: LoopJob) {
  const draft = '```rust\nfor entry in WalkDir::new(&root).max_depth(3) {\n    let entry = entry?;\n}\n```'
  if (job.material.question) return { draft }
  return { draft: 'Only where it changes what the code does: one level deep, it changes nothing.', question: 'This changed nothing on your past tasks. When should it apply?' }
}

/**
 * What shows a part in code, as the agent proposes it for `signal`: the
 * stand-in marks each part it follows with a comment naming it, so that's
 * what kelve looks for.
 */
export function signal(job: LoopJob) {
  const heading = /^###\s+(.+)$/m.exec(unfenced(job.material.part))?.[1]?.trim() ?? ''
  const escaped = heading.replace(/[.*+?^${}()|[\]\\]/g, '\\$&')
  return {
    signal: heading ? { kind: 'adds', pattern: `kelve-stand-in: ${escaped}`, files: [] } : null,
    why: 'The stand-in marks each part it follows with a comment naming it.',
  }
}

/** A run's spec, as `kelve check prepare` gives it. */
export type RunSpec = { run: string; work: string; home?: string; warm?: string | string[]; task: { prompt?: string }; outputs: { transcript?: string; guards?: string; answer?: string } }

/**
 * A job's run specs, as `kelve check prepare` gives them. When kelve first
 * offers the task's warm build (a spec with no run), the stand-in leaves it
 * unbuilt and prepares again, so its runs start cold.
 */
export async function prepared(prepare: () => Promise<{ runs: RunSpec[] }>) {
  let { runs } = await prepare()
  if (runs.length === 1 && runs[0].warm && !runs[0].run) ({ runs } = await prepare())
  return runs
}

/**
 * Starts a check's runs, as the jobs session would each as its own agent,
 * headless: here, the stand-in "runs" each by writing, in the run's copy, a
 * comment for every part of the skills it reads in the copy's own skills
 * folder (`.claude/skills`), where kelve adds the part to the run with it
 * alone, so a run with the part follows it and one without doesn't. Both
 * runs are the person's own agent, whose skills hold the part back while
 * it's checked; the stand-in has none of its own. Then its transcript, and
 * how its build and tests went. What to hand in.
 */
export async function runs(specs: RunSpec[]) {
  const { mkdirSync, readdirSync, readFileSync, writeFileSync, existsSync } = await import('node:fs')
  const { join } = await import('node:path')
  const out = []
  for (const s of specs) {
    const headings: string[] = []
    const project = join(s.work, '.claude', 'skills')
    for (const name of existsSync(project) ? readdirSync(project) : []) {
      const file = join(project, name, 'SKILL.md')
      if (!existsSync(file)) continue
      for (const line of readFileSync(file, 'utf8').split('\n')) if (line.startsWith('### ')) headings.push(line.slice(4).trim())
    }
    mkdirSync(join(s.work, 'src'), { recursive: true })
    writeFileSync(join(s.work, 'src', 'stand_in.rs'), `${headings.map((h) => `// kelve-stand-in: ${h}`).join('\n')}\nfn stand_in() {}\n`)
    if (s.outputs.transcript) writeFileSync(s.outputs.transcript, '{"type":"result","usage":{"input_tokens":1000,"output_tokens":200}}\n')
    if (s.outputs.guards) writeFileSync(s.outputs.guards, JSON.stringify({ build: 'passed', tests: 'passed' }))
    out.push({ run: s.run, finished: true, build: 'passed', tests: 'passed', said: 'Done.' })
  }
  return { runs: out }
}

/** A blind judge's fresh session, for `judge`: the stand-in can't tell. */
export function judge() {
  return { does: 'unclear' }
}

/**
 * A drawing, as the agent hands one in for `draw`: a whole character when
 * it's asked for a cat, else a party hat for the robot.
 */
export function draw(job: LoopJob) {
  const asked = unfenced(job.material.asked).toLowerCase()
  if (asked.includes('cat')) {
    const row = (at: number, text: string) => '.'.repeat(at) + text
    const rows = (pairs: Array<[number, number, string]>) => {
      const out: string[] = new Array(27).fill('')
      for (const [y, x, text] of pairs) out[y] = row(x, text)
      return out
    }
    return {
      drawing: {
        format: 'kelve-character/1',
        name: 'Stand-in cat',
        colours: { o: '#2b2f3a', b: 'body', e: 'eyes' },
        layers: {
          base: rows([[8, 6, 'o..........o'], [9, 6, 'oooooooooooo'], [10, 6, 'obbbbbbbbbbo'], [11, 6, 'obbbbbbbbbbo'], [12, 6, 'obbbbbbbbbbo'], [13, 6, 'oooooooooooo']]),
          eyes: rows([[11, 9, 'e....e']]),
          shut: rows([[12, 9, 'e....e']]),
        },
      },
    }
  }
  return {
    drawing: {
      format: 'kelve-part/1',
      name: 'Party hat',
      slot: 'hat',
      at: [9, 0],
      colours: { a: 'light', g: '#f4c84a', w: '#ffffff' },
      pixels: ['..ww..', '..gg..', '.aaaa.', 'agggga'],
    },
  }
}
