// The newcomer's agent, standing in: it starts kelve's tools as its agent's
// settings say to, `kelve mcp` from wherever setup found kelve, and speaks
// MCP to them on standard input and output, a JSON message a line, as
// Claude Code does. It has no model: what it hands in, it writes from the
// job's text (dev/example/loop.ts).

import { type ChildProcess, spawn } from 'node:child_process'
import { createWriteStream } from 'node:fs'
import { createInterface } from 'node:readline'

export type Said = { text: string; failed: boolean }

export type Tools = {
  /** What `initialize` said back. */
  initialize: () => Promise<Record<string, unknown>>
  /** The tools kelve offers, by name. */
  list: () => Promise<string[]>
  /** One tool call: its text, and whether it failed. */
  call: (name: string, args: Record<string, unknown>) => Promise<Said>
  stop: () => void
}

/** Starts `command args` in `cwd` with `env`, as the agent starts an MCP server; what it says on stderr goes to `log`. */
export function tools(command: string, args: string[], cwd: string, env: NodeJS.ProcessEnv, log: string): Tools {
  const server: ChildProcess = spawn(command, args, { cwd, env, stdio: ['pipe', 'pipe', 'pipe'] })
  server.stderr?.pipe(createWriteStream(log))
  let ended: string | null = null
  const waiting = new Map<number, { ok: (v: Record<string, unknown>) => void; no: (e: Error) => void }>()
  const end = (why: string) => {
    ended = why
    for (const w of waiting.values()) w.no(new Error(why))
    waiting.clear()
  }
  server.on('exit', (code) => end(`kelve’s tools stopped (${code ?? 'killed'}): see ${log}`))
  server.on('error', (e) => end(`kelve’s tools wouldn’t start: ${e.message}`))
  createInterface({ input: server.stdout! }).on('line', (line) => {
    let message: { id?: number; result?: Record<string, unknown>; error?: { message: string } }
    try {
      message = JSON.parse(line)
    } catch {
      return end(`kelve’s tools said something that isn’t JSON: ${line.slice(0, 200)}`)
    }
    const w = message.id === undefined ? undefined : waiting.get(message.id)
    if (!w) return
    waiting.delete(message.id!)
    if (message.error) w.no(new Error(`kelve’s tools said no: ${message.error.message}`))
    else w.ok(message.result ?? {})
  })
  let next = 0
  const ask = (method: string, params: unknown) =>
    new Promise<Record<string, unknown>>((ok, no) => {
      if (ended) return no(new Error(ended))
      const id = ++next
      waiting.set(id, { ok, no })
      server.stdin!.write(`${JSON.stringify({ jsonrpc: '2.0', id, method, params })}\n`)
    })
  return {
    initialize: async () => {
      const said = await ask('initialize', { protocolVersion: '2025-06-18', capabilities: {}, clientInfo: { name: 'claude-code', version: 'stand-in' } })
      server.stdin!.write(`${JSON.stringify({ jsonrpc: '2.0', method: 'notifications/initialized' })}\n`)
      return said
    },
    list: async () => ((await ask('tools/list', {})).tools as Array<{ name: string }>).map((t) => t.name),
    call: async (name, args) => {
      const r = (await ask('tools/call', { name, arguments: args })) as { content?: Array<{ text?: string }>; isError?: boolean }
      return { text: (r.content ?? []).map((c) => c.text ?? '').join('\n'), failed: r.isError === true }
    },
    stop: () => {
      server.stdin?.end()
      server.kill()
    },
  }
}
