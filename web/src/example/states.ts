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
    { name: 'arriving', title: 'Arriving: two lines and Start', path: '#/example/arrive', phone: true },
    { name: 'tour', title: 'The tour again, its first step: the standard agents lit', path: '#/example/tour', phone: true },
    { name: 'quarters', title: 'The quarters: Dot, the agents it’s on in, its look to change, a line learnt, and Who is Dot?', path: '#/example/quarters', phone: true },
    { name: 'quarters-new', title: 'The quarters before anything is learnt: nothing learnt yet, and no character', path: '#/example/quarters?as=new' },
    { name: 'room-sandbox', title: 'The sandbox, on the side of its page, until its page is built', path: '#/example/sim' },
    { name: 'log', title: 'The log: two sessions, when, how long, on which agent, and their reminders', path: '#/example/log', phone: true },
    { name: 'log-new', title: 'The log with no sessions yet', path: '#/example/log?as=new' },
    { name: 'session', title: 'A session, filled out from the agent’s own file: its reminders in place, and the picture of where it happened', path: '#/example/log/vat', phone: true },
    { name: 'session-hook', title: 'A session from what kelve’s hook saw, with what you said it should have done instead under a line', path: '#/example/log/totals' },
    { name: 'outside', title: 'Outside: The same table, and Three bullet points coming', path: '#/example/port', phone: true },
    { name: 'outside-new', title: 'Outside with no character yet: it’s flat out here, and the way to Who is Dot?', path: '#/example/port?as=new' },
    { name: 'episode', title: 'The same table, watched, in Dot’s own voice: its first line', path: '#/example/port/the-same-table', phone: true },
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
