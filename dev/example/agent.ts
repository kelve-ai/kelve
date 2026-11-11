// The example's agent: the account it writes of the ledger's change, as a
// person's agent would, through the same calls `kelve mcp` makes. It needs
// no model, so the sandbox and the end-to-end tests read the same believable
// content.

export type Job = { job: number; kind: string; about: string; material: Record<string, unknown> }

/** How the example's agent answers a job: its account, the one job it has. */
export function answer(job: Job): unknown {
  if (job.kind !== 'account') throw new Error(`a job the example's agent doesn't know: ${job.kind}`)
  return {
    decisions: [
      { chose: 'Built it on the server', over: ['Built it in the browser'], why: 'The list is paged.', kind: 'approach' },
      { chose: 'Tested it in Rust, and not in the browser', over: ['A browser test'], why: 'The button is only a link.', kind: 'check' },
    ],
    checks: 'I ran `cargo test`.',
  }
}
