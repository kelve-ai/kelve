// Someone new to kelve, from the start, as kelve.ai has them begin: their
// agent downloads the installer kelve.ai serves and runs it, with no
// terminal; it installs the newest release, from GitHub, into a home that's
// never had kelve, and sets it up, connecting Claude Code and adding kelve's
// hook. Then the agent starts kelve through the connection setup made, the
// person signs a browser in with the link their own kelve shows, the agent
// hands its work over and writes its debrief, and the debrief is there to
// open. No model and no keys: Claude Code's own command makes the
// connection, as it would for them, and a stand-in agent does the rest
// (mcp.ts). The hosted service is the stand-in, from the release's own
// source, so it speaks as that release expects.
//
// It runs every week, and by hand (.github/workflows/newcomer.yml). Try it
// against this checkout, packed as a release and served here, with
// `bun dev/kelve.ts newcomer --check`. When a step breaks, it says which.
//
//   NEWCOMER_INSTALLER   the installer to download (https://kelve.ai/install.sh)
//   KELVE_RELEASES       where it installs from, passed on (GitHub's latest release)
//   NEWCOMER_VERSION     the release it should install, as its tag names it (v0.2.0)
//   NEWCOMER_SOURCE      the release's source, for the example and its stand-in answers (this checkout)
//   KELVE_GRAPH_BIN      the stand-in hosted service, built from that source
//   NEWCOMER_PORT        their kelve's port (4680), so it never meets yours

import { spawnSync } from 'node:child_process'
import { appendFileSync, existsSync, mkdirSync, readFileSync, realpathSync, rmSync, writeFileSync } from 'node:fs'
import { join, resolve } from 'node:path'
import { expect, test } from '@playwright/test'
import { startGraph } from '../stack'
import { type Tools, tools } from './mcp'

const web = resolve(import.meta.dirname, '../..')
const out = join(import.meta.dirname, '.out')
const installer = process.env.NEWCOMER_INSTALLER ?? 'https://kelve.ai/install.sh'
const source = resolve(web, process.env.NEWCOMER_SOURCE ?? '..')
const port = Number(process.env.NEWCOMER_PORT ?? 4680)

const STEPS = [
  'kelve.ai serves the installer',
  'The installer installs kelve in a fresh home',
  'kelve setup, with no terminal, connects Claude Code and adds kelve’s hook',
  'Claude Code’s connection to kelve starts kelve',
  'kelve’s hook runs as Claude Code runs it',
  'The agent hands its work over, and a debrief is due',
  'A browser signs in with the link this kelve shows',
  'The agent writes its debrief, and kelve takes it',
  'The debrief arrives in the page they have open',
] as const

/** What each step came to, for the run's summary. */
const done: Array<[string, string | null]> = []

/** One step of the newcomer's path: when it breaks, the error says which, in words. */
async function step<T>(name: (typeof STEPS)[number], body: () => Promise<T>): Promise<T> {
  const n = STEPS.indexOf(name) + 1
  return test.step(name, async () => {
    try {
      const r = await body()
      done.push([name, null])
      console.log(`  ✓ ${n}. ${name}`)
      return r
    } catch (e) {
      const why = (e instanceof Error ? e.message : String(e)).split('\n')[0]
      done.push([name, why])
      console.log(`  ✗ ${n}. ${name}: ${why}`)
      throw new Error(`Step ${n} of ${STEPS.length} broke: ${name}.\n\n${e instanceof Error ? e.message : e}`)
    }
  })
}

/** The run's summary, on GitHub's page for it: each step, and where it broke. */
function summary() {
  const file = process.env.GITHUB_STEP_SUMMARY
  if (!file) return
  const broke = done.find(([, why]) => why)
  const lines = [
    broke ? `### A newcomer can’t get started: “${broke[0]}” broke` : '### A newcomer can install kelve and get their first debrief',
    '',
    `Installed with ${installer}${process.env.KELVE_RELEASES ? `, from ${process.env.KELVE_RELEASES}` : ', from GitHub’s latest release'}.`,
    '',
    ...STEPS.map((s, i) => {
      const d = done.find(([name]) => name === s)
      return `${i + 1}. ${!d ? '–' : d[1] ? '✗' : '✓'} ${s}${d?.[1] ? `: ${d[1]}` : ''}`
    }),
    '',
  ]
  appendFileSync(file, lines.join('\n'))
}

type Make = typeof import('../../../dev/example/make')
type Loop = typeof import('../../../dev/example/loop')

test('someone new installs kelve from kelve.ai, and their first debrief arrives and opens', async ({ page }) => {
  test.setTimeout(5 * 60_000)
  rmSync(out, { recursive: true, force: true })
  mkdirSync(out, { recursive: true })
  // A home that's never had kelve, nor Claude Code's settings.
  mkdirSync(join(out, 'home'))
  const home = realpathSync(join(out, 'home'))
  const bin = join(home, '.local/bin')
  const kelve = join(bin, 'kelve')
  const graph = await startGraph(port + 1, { log: 'e2e/newcomer/.out/graph.log' })
  let agent: Tools | undefined
  // Only what someone new has: no kelve settings of anyone's, and their
  // agent, Claude Code, running the installer. kelve opens no browser, so
  // it shows its links in its log, where this reads them.
  const theirs: NodeJS.ProcessEnv = {
    PATH: `${bin}:${process.env.PATH}`,
    HOME: home,
    TMPDIR: process.env.TMPDIR,
    LANG: process.env.LANG,
    CLAUDECODE: '1',
    KELVE_NO_BROWSER: '1',
    KELVE_BIND: `127.0.0.1:${port}`,
    KELVE_GRAPH_URL: graph.url,
    ...(process.env.KELVE_RELEASES ? { KELVE_RELEASES: process.env.KELVE_RELEASES } : {}),
  }
  const log = join(home, '.config/kelve/kelve.log')
  try {
    const script = await step('kelve.ai serves the installer', async () => {
      const res = await fetch(installer)
      expect(res.status, `${installer} said ${res.status}`).toBe(200)
      const text = await res.text()
      expect(text.startsWith('#!/bin/sh'), `${installer} isn’t the installer: it starts “${text.slice(0, 60)}”`).toBe(true)
      expect(text, `${installer} doesn’t set kelve up`).toMatch(/kelve"? setup/)
      const file = join(out, 'install.sh')
      writeFileSync(file, text)
      return file
    })

    const said = await step('The installer installs kelve in a fresh home', async () => {
      // Run by the agent: no terminal, so `[ -t 1 ]` is false, and setup
      // runs with nothing to ask.
      const run = spawnSync('sh', [script], { cwd: home, env: theirs, stdio: ['ignore', 'pipe', 'pipe'], timeout: 120_000 })
      const said = `${run.stdout}${run.stderr}`
      writeFileSync(join(out, 'install.log'), said)
      const last = said.trim().split('\n').at(-1)
      expect(run.status, `the installer stopped (${run.status}): ${last}\n\n${said}`).toBe(0)
      expect(said, `the installer didn’t say it installed kelve in ${bin}`).toContain(`kelve is installed in ${bin}.`)
      expect(existsSync(kelve), `there’s no kelve in ${bin}`).toBe(true)
      const version = spawnSync(kelve, ['--version'], { env: theirs }).stdout.toString().trim()
      const newest = process.env.NEWCOMER_VERSION?.replace(/^v/, '')
      if (newest) expect(version, 'kelve isn’t the newest release').toBe(`kelve ${newest}`)
      else expect(version, 'kelve didn’t say its version').toMatch(/^kelve \d+\.\d+\.\d+/)
      return said
    })

    const connection = await step('kelve setup, with no terminal, connects Claude Code and adds kelve’s hook', async () => {
      expect(said, 'setup didn’t connect Claude Code').toContain('Connected to Claude Code')
      expect(said, 'setup didn’t add the hook').toContain('one hook in Claude Code’s settings')
      expect(said, 'setup didn’t finish').toContain('kelve is set up.')
      const config = JSON.parse(readFileSync(join(home, '.claude.json'), 'utf8')) as { mcpServers?: Record<string, { command: string; args: string[] }> }
      const kelves = config.mcpServers?.kelve
      expect(kelves, 'Claude Code’s settings have no kelve').toBeDefined()
      expect(realpathSync(kelves!.command), 'Claude Code runs another kelve').toBe(realpathSync(kelve))
      expect(kelves!.args, 'Claude Code doesn’t run kelve mcp').toEqual(['mcp'])
      const settings = readFileSync(join(home, '.claude/settings.json'), 'utf8')
      expect(settings, 'Claude Code’s settings have no hook of kelve’s').toContain('kelve moment')
      return { ...kelves!, hooks: (JSON.parse(settings) as { hooks: Record<string, Array<{ hooks: Array<{ command: string }> }>> }).hooks }
    })

    // The project their agent works on: the example, on a branch, its change made.
    const { makeLedger, git, exampleChange } = (await import(join(source, 'dev/example/make.ts'))) as Make
    const { debrief } = (await import(join(source, 'dev/example/loop.ts'))) as Loop
    const project = join(out, 'ledger')
    makeLedger(project)
    git(project, 'checkout', '-q', '-b', 'retries')
    git(project, 'branch', '-f', 'main', 'HEAD~1')
    const { title, said: line } = exampleChange()

    await step('Claude Code’s connection to kelve starts kelve', async () => {
      agent = tools(connection.command, connection.args, project, theirs, join(out, 'mcp.log'))
      const hello = await agent.initialize()
      expect((hello.serverInfo as { name: string }).name, 'what Claude Code started isn’t kelve’s tools').toBe('kelve')
      expect(await agent.list(), 'kelve’s tools are missing some').toEqual(expect.arrayContaining(['open', 'next_job', 'hand_in']))
      const res = await fetch(`http://127.0.0.1:${port}/healthz`).catch(() => null)
      expect(res?.ok, `kelve isn’t answering on ${port}: see ${log}`).toBe(true)
    })

    await step('kelve’s hook runs as Claude Code runs it', async () => {
      const command = connection.hooks.UserPromptSubmit?.[0]?.hooks?.[0]?.command
      expect(command, 'there’s no hook for the person’s prompt').toBeDefined()
      const event = { session_id: 'newcomer', transcript_path: '', cwd: project, hook_event_name: 'UserPromptSubmit', prompt: 'Make calls to the bank safe to retry.' }
      const ran = spawnSync('sh', ['-c', command!], { cwd: project, env: theirs, input: JSON.stringify(event), timeout: 30_000 })
      expect(ran.status, `the hook stopped (${ran.status}): ${ran.stderr}`).toBe(0)
    })

    const id = await step('The agent hands its work over, and a debrief is due', async () => {
      const opened = await agent!.call('open', { what: 'worktree', path: '.', base: 'main', title, said: line })
      expect(opened.failed, opened.text).toBe(false)
      expect(opened.text, 'kelve didn’t ask for a debrief').toContain('A debrief of this work is due')
      return Number(/giving for: (\d+)/.exec(opened.text)![1])
    })

    await step('A browser signs in with the link this kelve shows', async () => {
      // The newest link in their kelve's own log: the one for what was opened.
      const links = [...readFileSync(log, 'utf8').matchAll(/https?:\/\/\S+\/signin\?token=[\w-]+(?:&opened=\d+)?/g)].map((m) => m[0])
      const link = links.findLast((l) => l.endsWith(`&opened=${id}`)) ?? links.at(-1)
      expect(link, `kelve showed no link to sign in with: see ${log}`).toBeDefined()
      await page.goto(link!)
      // To the debrief that's on its way.
      await expect(page, 'the link didn’t lead to the debrief on its way').toHaveURL(/#\/debrief\/\d+$/)
      const origin = new URL(page.url()).origin
      expect((await page.request.get(`${origin}/api/settings`)).ok(), 'the browser isn’t signed in').toBe(true)
    })

    await step('The agent writes its debrief, and kelve takes it', async () => {
      const job = await agent!.call('next_job', { for: id })
      expect(job.failed, job.text).toBe(false)
      const number = /^Job (\d+) \(/.exec(job.text)
      expect(number, `next_job gave no job: ${job.text.slice(0, 200)}`).not.toBeNull()
      // The change, as the job's text shows it, fenced.
      const material = job.text.slice(job.text.indexOf('The material:'), job.text.indexOf('Hand in your answer'))
      const change = /^change:\n(<([\w-]+)[^>]*>\n[\s\S]*?\n<\/\2>)/m.exec(material)?.[1] ?? material
      const answer = debrief({ material: { change, work: { title } } })
      const taken = await agent!.call('hand_in', { job: Number(number![1]), answer, for: id, more: false })
      expect(taken.failed, taken.text).toBe(false)
      expect(taken.text, `kelve didn’t take the debrief: ${taken.text}`).toMatch(/^Taken/)
    })

    await step('The debrief arrives in the page they have open', async () => {
      await expect(page, 'the page isn’t the debrief').toHaveURL(/#\/debrief\/\d+$/)
      await expect(page.getByRole('heading', { level: 1, name: title }), 'the page isn’t this debrief').toBeVisible()
      // Written, not still on its way: the first thing to go through, to write on, beside the code.
      await expect(page.getByRole('textbox', { name: /Your notes on/ }).first(), 'the debrief didn’t arrive in the page').toBeVisible()
      await expect(page.getByRole('complementary', { name: 'The code' }), 'the debrief has no code beside it').toBeVisible()
    })
  } finally {
    summary()
    agent?.stop()
    if (existsSync(kelve)) spawnSync(kelve, ['stop'], { env: theirs, timeout: 20_000 })
    graph.stop()
    // What their kelve said, beside the rest, for when a step broke.
    if (existsSync(log)) writeFileSync(join(out, 'kelve.log'), readFileSync(log))
  }
})
