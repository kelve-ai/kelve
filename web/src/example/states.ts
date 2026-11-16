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
    { name: 'arriving', title: 'Arriving, 1 of 5: agents do the work now, over the ship at work', path: '#/example/arrive', phone: true },
    { name: 'arriving-2', title: 'Arriving, 2 of 5: Standard Co. trained them, and the room its grey agents are in lit', path: '#/example/arrive?as=arrive-2' },
    { name: 'arriving-3', title: 'Arriving, 3 of 5: your years of knowing better, and one grey agent in the quarters', path: '#/example/arrive?as=arrive-3' },
    { name: 'arriving-4', title: 'Arriving, 4 of 5: kelve puts them there, as its colour comes up', path: '#/example/arrive?as=arrive-4' },
    { name: 'arriving-5', title: 'Arriving, 5 of 5: it’s yours, and its quarters lit', path: '#/example/arrive?as=arrive-5', phone: true },
    { name: 'naming', title: 'Name it: the agent, arrows for its shape, its name, its colours and Keep', path: '#/example/arrive?as=name', phone: true },
    { name: 'tour', title: 'The tour, its first room: the sandbox lit, and what it’s for', path: '#/example/arrive?as=tour-1', phone: true },
    { name: 'tour-outside', title: 'The tour, its last room: Outside, closed for now', path: '#/example/tour?as=tour-4' },
    { name: 'quarters', title: 'The quarters: its name, Claude Code, what the quarters do, and its lines by moment with how each has been used', path: '#/example/quarters', phone: true },
    { name: 'quarters-open', title: 'The quarters, a line opened: in full, your words, where it was taught, Change and Take it out', path: '#/example/quarters?open=2' },
    { name: 'quarters-new', title: 'The quarters before anything is named or learnt', path: '#/example/quarters?as=new' },
    { name: 'quarters-character', title: 'Who is Pip?: its file in the editor, its keys and what you wrote', path: '#/example/quarters/who', phone: true },
    { name: 'quarters-character-told', title: 'Who is Pip?, what kelve tells Pip opened at the foot', path: '#/example/quarters/who?told=1' },
    { name: 'quarters-character-new', title: 'Who is your agent?, nothing written: each key with an example, faint', path: '#/example/quarters/who?as=new' },
    { name: 'quarters-look', title: 'Change look: the naming screen, from the quarters', path: '#/example/quarters/look' },
    { name: 'compare', title: 'Compare with standard: a task to choose, then Claude Code without kelve and with it', path: '#/example/quarters/compare', phone: true },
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
    { name: 'log', title: 'The log: each session, when, how long, on which agent, its reminders, and how often it did it your way', path: '#/example/log', phone: true },
    { name: 'log-new', title: 'The log with no sessions yet', path: '#/example/log?as=new' },
    { name: 'session', title: 'A session in the editor’s look: kelve’s lines marked, what came back, and your way in green', path: '#/example/log/vat', phone: true },
    { name: 'session-long', title: 'A long session: what you asked, kelve’s lines with the step either side, and the rest folded', path: '#/example/log/ledger' },
    { name: 'session-instead', title: 'A session with what you said it should have done under a step, and kelve learnt this', path: '#/example/log/totals' },
    { name: 'session-writing', title: 'A session, writing what it should have done under a step', path: '#/example/log/vat?write=5' },
    { name: 'outside', title: 'Outside: nothing out here yet', path: '#/example/port', phone: true },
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
