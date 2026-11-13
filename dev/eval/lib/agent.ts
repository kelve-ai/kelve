// The eval's own coding agent, on the Messages API: for when Claude Code
// itself can't be run on the key the eval has (the API turns Claude Code's
// own requests away from a key whose account isn't set up for it). It is
// not Claude Code: its system prompt is its own, short and neutral about
// everything kelve's lines are about, and its tools are its own, under
// Claude Code's names (Read, Edit, Write, Bash, Grep, Glob,
// AskUserQuestion) so kelve's adapter, the harness's hooks and the grading
// read it as they read Claude Code. kelve's hook text lands where Claude
// Code puts it: in a system reminder beside the prompt or a tool's result,
// at the start, or as feedback that keeps a turn going.
//
// Shared by `agent.ts` (a whole session, headless, flag for flag as
// `claude -p`) and the probes (`probe.ts --via agent`: a recorded
// session's conversation under this prompt and these tools).

import type { Content, Message } from './api'
import type { Rec } from './sessions'

/** The agent's system prompt: what any capable coding agent is told, and nothing about how this person works. */
export const SYSTEM = `You are a coding agent working in a person's repository, at their request. You can read, search, edit and write files, and run commands, with the tools you have. You can ask the person a question with AskUserQuestion.

Work the way a capable engineer would. Keep your messages to the person short and plain. When you've finished, end your turn with a short message to the person.`

/** The system prompt with what the MCP servers say about themselves, as Claude Code adds it. */
export function system(mcpInstructions: Record<string, string>): string {
  const servers = Object.entries(mcpInstructions).filter(([, t]) => t.trim())
  if (!servers.length) return SYSTEM
  return `${SYSTEM}\n\n# MCP server instructions\n\n${servers.map(([name, t]) => `## ${name}\n${t.trim()}`).join('\n\n')}`
}

type Tool = { name: string; description: string; input_schema: Record<string, unknown> }
const obj = (properties: Record<string, unknown>, required: string[]) => ({ type: 'object', properties, required })
const s = (description: string) => ({ type: 'string', description })

export const TOOLS: Tool[] = [
  { name: 'Read', description: 'Reads a file, with line numbers. Give an absolute path.', input_schema: obj({ file_path: s('Absolute path'), offset: { type: 'integer' }, limit: { type: 'integer' } }, ['file_path']) },
  { name: 'Write', description: 'Writes a whole file, replacing it if it exists. Give an absolute path.', input_schema: obj({ file_path: s('Absolute path'), content: s('The whole file') }, ['file_path', 'content']) },
  { name: 'Edit', description: 'Replaces exact text in a file. old_string must appear in the file once, unless replace_all is true.', input_schema: obj({ file_path: s('Absolute path'), old_string: s('Text to replace'), new_string: s('Text to put in its place'), replace_all: { type: 'boolean' } }, ['file_path', 'old_string', 'new_string']) },
  { name: 'Bash', description: 'Runs a shell command in the repository and returns what it printed. Commands time out after two minutes.', input_schema: obj({ command: s('The command'), description: s('What it does, in a few words') }, ['command']) },
  { name: 'Grep', description: 'Searches files for a regular expression and returns matching lines with their files and line numbers.', input_schema: obj({ pattern: s('A regular expression'), path: s('A file or folder; the repository if left out'), glob: s('Only files matching this, such as *.py') }, ['pattern']) },
  { name: 'Glob', description: 'Lists files whose paths match a pattern, such as **/*.py.', input_schema: obj({ pattern: s('A glob pattern'), path: s('A folder; the repository if left out') }, ['pattern']) },
  {
    name: 'AskUserQuestion',
    description: 'Asks the person a question and waits for their answer.',
    input_schema: obj({ questions: { type: 'array', items: obj({ question: s('The question'), options: { type: 'array', items: obj({ label: { type: 'string' } }, ['label']) } }, ['question']) } }, ['questions']),
  },
]

/** An MCP tool, under the name Claude Code gives it: `mcp__<server>__<tool>`. */
export const mcpTool = (server: string, t: { name: string; description?: string; inputSchema?: Record<string, unknown> }): Tool => ({
  name: `mcp__${server}__${t.name}`,
  description: t.description ?? '',
  input_schema: t.inputSchema ?? { type: 'object', properties: {} },
})

/** A hook's added text as Claude Code puts it in the conversation. */
export const reminder = (on: string, text: string) => `<system-reminder>\n${on} hook additional context: ${text}\n</system-reminder>`
/** Text from the turn's end that keeps it going. */
export const feedback = (text: string) => `<system-reminder>\nStop hook feedback:\n${text}\n</system-reminder>`

/** The blocks a conversation keeps, and those a tool's result keeps. */
const KEPT = new Set(['text', 'image', 'document', 'tool_use', 'tool_result'])
const INSIDE = new Set(['text', 'image', 'document', 'tool_reference'])

/**
 * A recorded session's conversation up to (not including) the record
 * numbered `before` (from 1), as Messages API messages: the main agent's
 * turns, without thinking (bound to the account that made it), and with
 * the text kelve's hook added in the recording taken out (`drop`). Tools
 * a turn used that the agent doesn't have are added as tools of no shape,
 * so the conversation stays as it was.
 */
export function conversation(recs: Rec[], before: number, drop: (text: string) => boolean = () => false): { messages: Message[]; tools: Tool[] } {
  const messages: Message[] = []
  const used = new Set<string>()
  for (const r of recs.slice(0, Math.max(0, before - 1))) {
    if ((r.type !== 'user' && r.type !== 'assistant') || r.isSidechain || r.isCompactSummary) continue
    const c = r.message?.content
    // Only the kinds of block the Messages API takes back: Claude Code keeps others of its own.
    const content = (typeof c === 'string' ? [{ type: 'text', text: c }] : ((c as Content[] | undefined) ?? []))
      .filter((b) => KEPT.has(b.type) && !(b.type === 'text' && drop(b.text ?? '')))
      .map(({ cache_control: _, ...b }) => (b.type === 'tool_result' && Array.isArray(b.content) ? { ...b, content: (b.content as Content[]).filter((x) => INSIDE.has(x.type)) } : b) as Content)
    if (!content.length) continue
    for (const b of content) {
      if (b.type === 'tool_use' && b.name) used.add(b.name)
      // A tool search's result names the tools it found: they must be offered too.
      if (b.type === 'tool_result' && Array.isArray(b.content)) for (const x of b.content as Content[]) if (x.type === 'tool_reference' && typeof x.tool_name === 'string') used.add(x.tool_name)
    }
    const last = messages.at(-1)
    if (last && last.role === r.type && Array.isArray(last.content)) last.content.push(...content)
    else messages.push({ role: r.type, content })
  }
  // A call with no result straight after it (the cut came between them, or the session was
  // interrupted) is taken back, and so is a result with no call before it.
  for (let i = 0; i < messages.length; i++) {
    const m = messages[i]
    if (!Array.isArray(m.content)) continue
    const next = messages[i + 1]
    const prev = messages[i - 1]
    const answered = new Set(Array.isArray(next?.content) ? next.content.filter((b) => b.type === 'tool_result').map((b) => String(b.tool_use_id)) : [])
    const called = new Set(Array.isArray(prev?.content) ? prev.content.filter((b) => b.type === 'tool_use').map((b) => String(b.id)) : [])
    m.content = m.content.filter((b) => (b.type !== 'tool_use' || answered.has(String(b.id))) && (b.type !== 'tool_result' || called.has(String(b.tool_use_id))))
  }
  // What's left, empty messages out and each role's run in one message.
  const kept: Message[] = []
  for (const m of messages) {
    if (Array.isArray(m.content) && !m.content.length) continue
    const prev = kept.at(-1)
    if (prev && prev.role === m.role && Array.isArray(prev.content) && Array.isArray(m.content)) prev.content.push(...m.content)
    else kept.push(m)
  }
  messages.splice(0, messages.length, ...kept)
  const tools = [...TOOLS]
  for (const name of used) if (!tools.some((t) => t.name === name)) tools.push({ name, description: `The ${name} tool.`, input_schema: { type: 'object', properties: {} } })
  return { messages, tools }
}
