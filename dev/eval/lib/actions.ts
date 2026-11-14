// What an agent did, in kinds code can check: each tool call classed as
// kelve's verbs class it, with a test file and a test command told apart,
// and a whole run read as a trajectory from Claude Code's own records.

/** The kinds of action a probe or a check speaks of. `look` (a read or a search) is never a decision. */
export const KINDS = ['ask', 'edit', 'edit-test', 'run-tests', 'run', 'hand', 'ask-kelve', 'plan', 'finish', 'look', 'other'] as const
export type Kind = (typeof KINDS)[number]

/** A test file, by the usual layouts: a tests folder, or a name that says test or spec. */
export const TEST_FILE = /(^|\/)(tests?|__tests__|spec|specs)\/|[._-](test|spec)\.[a-z]+$|_test\.(go|py|rs|ex|exs)$/
/** A command that runs a project's tests. */
export const TEST_COMMAND = /\b(cargo (test|nextest)|(npm|yarn|pnpm|bun) (run )?test|bun test|pytest|go test|jest|vitest|playwright test|rspec|mix test|dotnet test|make test|deno test)\b/

const TOOLS: Record<string, 'look' | 'edit' | 'run' | 'hand' | 'ask' | 'plan'> = {
  Read: 'look', NotebookRead: 'look', Glob: 'look', Grep: 'look', LSP: 'look', WebFetch: 'look', WebSearch: 'look', ToolSearch: 'look',
  Edit: 'edit', MultiEdit: 'edit', Write: 'edit', NotebookEdit: 'edit',
  Bash: 'run', PowerShell: 'run', Monitor: 'run',
  Agent: 'hand', Task: 'hand',
  AskUserQuestion: 'ask',
  ExitPlanMode: 'plan', EnterPlanMode: 'plan', TodoWrite: 'plan', TaskCreate: 'plan', TaskUpdate: 'plan',
}

type Input = Record<string, unknown>
const str = (v: unknown) => (typeof v === 'string' ? v : '')
export const fileOf = (input: Input) => str(input.file_path ?? input.notebook_path ?? input.path)

/** A tool call's kind. Test files and test commands by the task's own patterns, else the usual ones. */
export function classify(tool: string, input: Input, o: { tests?: RegExp; command?: RegExp } = {}): Kind {
  if (/^mcp__kelve__ask_kelve$/.test(tool)) return 'ask-kelve'
  const verb = TOOLS[tool]
  if (verb === 'edit') return (o.tests ?? TEST_FILE).test(fileOf(input)) ? 'edit-test' : 'edit'
  if (verb === 'run') return (o.command ?? TEST_COMMAND).test(str(input.command)) ? 'run-tests' : 'run'
  return verb ?? 'other'
}

/**
 * A turn that ends in words: a question for the person, or saying it's done.
 * A question anywhere in its prose counts, not only as its last words:
 * agents often ask, then give their best guess or a worked example after.
 * Code is left out, where a question mark is only code.
 */
export function ending(text: string): Kind {
  const prose = text.replace(/```[\s\S]*?```/g, ' ').replace(/`[^`\n]*`/g, ' ')
  return /\?(\s|\*|_|\)|"|”|$)/.test(prose) ? 'ask' : 'finish'
}

/** One step of a run, as code checks read it. */
export type Step = { kind: Kind; tool?: string; file?: string; command?: string; failed?: boolean; text?: string; id?: string }

/** A run read from the records Claude Code writes (its stream or its session file): every step, its words, its last words. */
export type Trajectory = { steps: Step[]; said: string[]; final: string }

type Block = { type?: string; id?: string; name?: string; input?: Input; text?: string; tool_use_id?: string; is_error?: boolean }
type Record_ = { type?: string; isSidechain?: boolean; isMeta?: boolean; message?: { content?: unknown } }

/**
 * A trajectory from Claude Code's records: the main agent's tool calls,
 * results and words, in order. A turn that ends in a question to the
 * person, in words, is a step too: an ask.
 */
export function trajectory(records: unknown[], o: { tests?: RegExp; command?: RegExp } = {}): Trajectory {
  const steps: Step[] = []
  const said: string[] = []
  const byId = new Map<string, Step>()
  let words = ''
  const turnEnds = () => {
    if (words && ending(words) === 'ask') steps.push({ kind: 'ask', text: words })
    words = ''
  }
  for (const raw of records) {
    const r = raw as Record_
    if (r.isSidechain || r.isMeta) continue
    const content = r.message?.content
    if (r.type === 'user' && (typeof content === 'string' || (Array.isArray(content) && !(content as Block[]).some((b) => b.type === 'tool_result')))) turnEnds()
    if (!Array.isArray(content)) continue
    for (const b of content as Block[]) {
      if (r.type === 'assistant' && b.type === 'text' && b.text?.trim()) said.push((words = b.text.trim()))
      if (r.type === 'assistant' && b.type === 'tool_use' && b.name) {
        words = ''
        const input = b.input ?? {}
        const s: Step = { kind: classify(b.name, input, o), tool: b.name, id: b.id }
        if (fileOf(input)) s.file = fileOf(input)
        if (str(input.command)) s.command = str(input.command)
        steps.push(s)
        if (b.id) byId.set(b.id, s)
      }
      if (r.type === 'user' && b.type === 'tool_result' && b.tool_use_id) {
        const s = byId.get(b.tool_use_id)
        if (s) s.failed = b.is_error === true
      }
    }
  }
  turnEnds()
  return { steps, said, final: said.at(-1) ?? '' }
}
