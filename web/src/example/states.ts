// Every state of every screen, drawn from the example with no server: the
// states gallery shows them side by side, and the screenshot tests compare each
// with how it looked.

export type State = {
  /** A name for its screenshots: `settings-model`. */
  name: string
  /** What it shows, in a few words. */
  title: string
  /** The example's address for it. */
  path: string
  /** Also drawn at a phone's width. */
  phone?: boolean
}

export function states(): State[] {
  return [
    { name: 'home', title: 'Home, signed out: the card, the four rooms, and the line on signing in', path: '#/example/home', phone: true },
    { name: 'home-signed-in', title: 'Home, signed in: the lead in the card’s bracket, and no line', path: '#/example/home?as=signed-in' },
    { name: 'home-opening', title: 'Home, signing in: continue in your browser', path: '#/example/home?as=opening' },
    { name: 'arriving', title: 'Arriving: two lines, a name to give, and Start', path: '#/example/arrive?as=new', phone: true },
    { name: 'arriving-named', title: 'Arriving, the name given', path: '#/example/arrive' },
    { name: 'tour', title: 'The tour again, its first step: the standard agents lit', path: '#/example/tour', phone: true },
    { name: 'quarters', title: 'The quarters: its name, a switch for each agent it’s in, its look to change, a line learnt, and the way to its character', path: '#/example/quarters', phone: true },
    { name: 'quarters-new', title: 'The quarters before anything is named or learnt: a name to give, nothing learnt yet, and no character', path: '#/example/quarters?as=new' },
    { name: 'quarters-character', title: 'Who is Pip?: its character’s file, opened from the quarters, with the legend', path: '#/example/quarters/who', phone: true },
    { name: 'sandbox', title: 'The sandbox: its folders of tasks, with New folder and Import, the title in a rail, and See the format at the top', path: '#/example/sim', phone: true },
    { name: 'sandbox-problem', title: 'The sandbox, after importing a file with a mistake: the mistake and its line under the folder, in plain words', path: '#/example/sim?as=problem' },
    { name: 'sandbox-format', title: 'See the format: what a task file is, the first task as its file, the moments, and the line for your coding agent', path: '#/example/sim?panel=format', phone: true },
    { name: 'task', title: 'The first task as it opens: the situation, Standard Co.’s flow, and Start here in the bar', path: '#/example/sim/your-first-flow', phone: true },
    { name: 'task-tried', title: 'The first task, tried: its changed lines marked, what it taught in the bar, the next hint, and Next', path: '#/example/sim/your-first-flow?as=end', phone: true },
    { name: 'task-learnt', title: 'What Pip learnt: each line in full, New or Updated with what it was, Change and Take it out', path: '#/example/sim/your-first-flow?as=end&panel=learnt', phone: true },
    { name: 'task-language', title: 'Language: steps, blocks, helpers and why, each coloured as the editor colours it', path: '#/example/sim/your-first-flow?panel=language', phone: true },
    { name: 'try', title: 'Try it: a new situation of the same kind, Claude Code without kelve and with it, Pip’s steps that follow your flow marked', path: '#/example/sim/your-first-flow/try', phone: true },
    { name: 'try-writing', title: 'Try it, learnt and writing: what was learnt in the bar, the situation and both runs being written', path: '#/example/sim/your-first-flow/try?as=writing' },
    { name: 'try-running', title: 'Try it, one run back: the run without kelve, and the one with it still being written', path: '#/example/sim/your-first-flow/try?as=running' },
    { name: 'try-fallback', title: 'Try it with no yes to start the agent: said plainly, and their model in kelve’s own agent', path: '#/example/sim/your-first-flow/try?as=fallback' },
    { name: 'try-failed', title: 'Try it when there’s no situation to run on: what to do, in a sentence', path: '#/example/sim/your-first-flow/try?as=failed' },
    { name: 'log', title: 'The log: two sessions, when, how long, on which agent, and their reminders', path: '#/example/log', phone: true },
    { name: 'log-new', title: 'The log with no sessions yet', path: '#/example/log?as=new' },
    { name: 'session', title: 'A session, filled out from the agent’s own file: its reminders in place, and the picture of where it happened', path: '#/example/log/vat', phone: true },
    { name: 'session-hook', title: 'A session from what kelve’s hook saw, with what you said it should have done instead under a line', path: '#/example/log/totals' },
    { name: 'outside', title: 'Outside: its room, and nothing out here yet', path: '#/example/port', phone: true },
    { name: 'settings-account', title: 'Settings: account, signed out, and deleting everything', path: '#/example/settings/account', phone: true },
    { name: 'settings-account-signed-in', title: 'Settings: account, signed in', path: '#/example/settings/account?as=signed-in' },
    { name: 'settings-model', title: 'Settings: kelve’s model, a key kept and the model chosen', path: '#/example/settings/model', phone: true },
    { name: 'settings-model-no-key', title: 'Settings: kelve’s model with no key, and the key written in the page', path: '#/example/settings/model?as=no-key' },
    { name: 'settings-agents', title: 'Settings: agents, those connected, and how to connect another', path: '#/example/settings/agents' },
    { name: 'settings-appearance', title: 'Settings: appearance, light, dark or as the computer is', path: '#/example/settings/appearance' },
    { name: 'settings-about', title: 'Settings: about, this kelve, its docs and source, and the tour again', path: '#/example/settings/about' },
    { name: 'settings-about-update', title: 'Settings: about, with a newer kelve out', path: '#/example/settings/about?as=update' },
    { name: 'kit', title: 'Controls: buttons, choices and something to copy', path: '#/example/kit', phone: true },
    { name: 'kit-toast', title: 'Controls: a toast', path: '#/example/kit?as=toast' },
  ]
}
