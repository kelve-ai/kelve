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
    { name: 'room-sandbox', title: 'The sandbox: the room on the side, and the areas by name, Start here first', path: '#/example/sim', phone: true },
    { name: 'sandbox-lesson-1', title: 'The tutorial as it opens: Standard Co.’s flow, and its first step, to run it', path: '#/example/sim/your-first-flow?as=lesson-1', phone: true },
    { name: 'sandbox-lesson-2', title: 'The tutorial, run once: the second step, to ask', path: '#/example/sim/your-first-flow?as=lesson-2', phone: true },
    { name: 'sandbox-lesson-3', title: 'The tutorial: an ask of their own, marked as what kelve learns from, and the third step, a when block', path: '#/example/sim/your-first-flow?as=lesson-3' },
    { name: 'sandbox-lesson-4', title: 'The tutorial: a reason in the block, and the fourth step, before and after', path: '#/example/sim/your-first-flow?as=lesson-4' },
    { name: 'sandbox-lesson-5', title: 'The tutorial: the last step, saying it their way', path: '#/example/sim/your-first-flow?as=lesson-5' },
    { name: 'sandbox-stopped', title: 'The tutorial without its block: the run stops on the failing test, and Standard Co.’s block is offered', path: '#/example/sim/your-first-flow?as=stopped', phone: true },
    { name: 'sandbox-end', title: 'The tutorial run to its end: what kelve learns', path: '#/example/sim/your-first-flow?as=end', phone: true },
    { name: 'sandbox-beside', title: 'Beside Standard Co.’s: the two flows, lines matched', path: '#/example/sim/your-first-flow/beside?as=end', phone: true },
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
