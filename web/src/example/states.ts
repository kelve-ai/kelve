// Every state of every screen, drawn from the example with no server: the
// states gallery shows them side by side, and the screenshot tests compare each
// with how it looked.

export type State = {
  /** A name for its screenshots: `q-part`. */
  name: string
  /** What it shows, in a few words. */
  title: string
  /** The example's address for it. */
  path: string
  /** Also drawn at a phone's width. */
  phone?: boolean
  /** Drawn at this width rather than a desktop's: a laptop's, say. */
  width?: number
  /** What's clicked, by the words it shows, once it's drawn: a fold, opened. */
  clicks?: string[]
  /** What's pointed at, by the words it shows: a row of a list, showing what you can do with it. */
  /** What's pointed at, by its selector: kelve's name, showing where it leads. */
  hovers?: string
}

export function states(): State[] {
  return [
    // Home (LoopHome), and with no key for kelve's model.
    { name: 'home-no-key', title: 'Home with no key for kelve’s model: one thing, the way to Settings to add one', path: '#/example/home?as=needs-key', phone: true },
    { name: 'settings-agent', title: 'Settings: agents, those connected, and kelve starting yours for comparisons', path: '#/example/settings/agent', phone: true },
    { name: 'settings-model', title: 'Settings: kelve’s model, a key kept, the model chosen, what it used today and this week, and the daily limit', path: '#/example/settings/model', phone: true },
    { name: 'settings-model-no-key', title: 'Settings: kelve’s model with no key, and the key written in the page', path: '#/example/settings/model?as=no-key' },
    { name: 'settings-model-over', title: 'Settings: kelve’s model past today’s limit, its jobs waiting until tomorrow', path: '#/example/settings/model?as=over' },
    { name: 'settings-reading', title: 'Settings: reading, how code and text look', path: '#/example/settings/reading' },
    { name: 'settings-privacy', title: 'Settings: privacy, what leaves and deleting everything', path: '#/example/settings/privacy' },
    { name: 'settings-about', title: 'Settings: about, this kelve and where its docs are', path: '#/example/settings/about' },
    { name: 'loop-home', title: 'Home in the loop, the one page: the work handed over, Look over what it decided, its three questions, and one persona', path: '#/example/home?as=loop', phone: true },
    { name: 'loop-home-three', title: 'Home in the loop: three personas, each with how many rules, and which is on', path: '#/example/home?as=loop-three', phone: true },
    { name: 'loop-home-naming', title: 'Home in the loop: a new persona, named in place', path: '#/example/home?as=loop-naming' },
    { name: 'loop-home-rules', title: 'Home in the loop: it followed your rules three times, said once, quietly', path: '#/example/home?as=loop-rules' },
    { name: 'loop-home-reading', title: 'Home in the loop: reading what your agent did', path: '#/example/home?as=loop-reading' },
    { name: 'loop-home-empty', title: 'Home in the loop: nothing handed over yet', path: '#/example/home?as=loop-empty' },
    { name: 'log', title: 'The decision log: a handful of decisions worth a look, a subagent’s one step in, the rest folded, a soft band where you are', path: '#/example/log/7', phone: true },
    { name: 'log-open', title: 'The decision log, opened: what it did in the code face, why, what else it could have done, and the line to type in', path: '#/example/log/7?as=open', phone: true },
    { name: 'log-pasted', title: 'The decision log: a long message with a pasted block, as plain words, two lines and All of it', path: '#/example/log/7?as=pasted', phone: true },
    { name: 'log-pasted-whole', title: 'The decision log: the long message, all of it', path: '#/example/log/7?as=pasted-whole' },
    { name: 'log-sub', title: 'The decision log: a subagent’s decision, opened, under the one that handed it the work', path: '#/example/log/7?as=sub', phone: true },
    { name: 'log-twenty', title: 'The decision log: twenty requests and sixty decisions, at a glance', path: '#/example/log/7?as=twenty' },
    { name: 'log-fix', title: 'The decision log: typing is correcting', path: '#/example/log/7?as=fix' },
    { name: 'log-kept', title: 'The decision log: your words, and what your agent will now be told', path: '#/example/log/7?as=kept' },
    { name: 'log-mismatch', title: 'The decision log: a red dot, and its sentence in place of why', path: '#/example/log/7?as=mismatch' },
    { name: 'log-smaller', title: 'The decision log: the smaller ones, unfolded', path: '#/example/log/7?as=smaller' },
    { name: 'log-rules', title: 'The decision log: green dots where it followed your rules', path: '#/example/log/7?as=rules' },
    { name: 'log-rules-open', title: 'The decision log: a decision that followed your rule, opened, with the rule in grey', path: '#/example/log/7?as=rules-open' },
    { name: 'log-long', title: 'The decision log: a long session, three requests, still a handful of lines', path: '#/example/log/7?as=long' },
    { name: 'log-reading', title: 'The decision log: reading what your agent did', path: '#/example/log/7?as=reading' },
    { name: 'questions', title: 'A question: the decision it’s about and its paths not taken, the question, and a line to answer in', path: '#/example/log/7/questions', phone: true },
    { name: 'questions-typed', title: 'A question: typing is answering', path: '#/example/log/7/questions?as=q-typed' },
    { name: 'questions-kept', title: 'A question answered: your words, what your agent will now be told, and the next rising in', path: '#/example/log/7/questions?as=q-kept' },
    { name: 'questions-none', title: 'No more questions, and back to the log', path: '#/example/log/7/questions?as=none' },
    { name: 'decide-three', title: 'A persona: three rules under kelve’s headings', path: '#/example/decide?as=three', phone: true },
    { name: 'decide', title: 'A persona: twenty-five rules in five groups, and the way into comparing', path: '#/example/decide' },
    { name: 'decide-one', title: 'A persona: a rule opened to your words that made it', path: '#/example/decide?as=one' },
    { name: 'decide-three-of', title: 'A persona: a rule three of your answers made', path: '#/example/decide?as=threeof' },
    { name: 'decide-typing', title: 'A persona: typing over a rule changes it', path: '#/example/decide?as=typing' },
    { name: 'decide-adding', title: 'A persona: adding one', path: '#/example/decide?as=adding' },
    { name: 'decide-again', title: 'A persona: a rule that isn’t working says so in one red line', path: '#/example/decide?as=again' },
    { name: 'persona-off', title: 'A persona that isn’t on: its rules, and Turn it on', path: '#/example/persona/2' },
    { name: 'persona-naming', title: 'A persona’s name, typed over to rename it', path: '#/example/persona/2?as=naming' },
    { name: 'decide-empty', title: 'A persona: nothing yet, its name and the way to add a rule', path: '#/example/decide?as=empty', phone: true },
    { name: 'compare-start', title: 'Comparing: the past task, how many runs it is, and Start', path: '#/example/compare?as=start' },
    { name: 'compare-running', title: 'Comparing: how far the runs have got', path: '#/example/compare?as=running' },
    { name: 'compare', title: 'Comparing: one difference at a time, ← or →', path: '#/example/compare', phone: true },
    { name: 'compare-only', title: 'Comparing: only one run did this, facing Didn’t do this', path: '#/example/compare?as=only' },
    { name: 'compare-won', title: 'Comparing, revealed: you preferred the one with how you decide, against nothing and against someone else’s rules', path: '#/example/compare?as=won', phone: true },
    { name: 'compare-lost', title: 'Comparing, revealed: where your rules lost, and the way to change the rule behind it', path: '#/example/compare?as=lost' },
    { name: 'kit', title: 'Controls: buttons, choices, fields, chips, the character and markdown with notes beside it', path: '#/example/kit', phone: true },
    { name: 'kit-dialog', title: 'Controls: a dialog over the page', path: '#/example/kit?as=dialog' },
    { name: 'kit-toast', title: 'Controls: a toast', path: '#/example/kit?as=toast' },
  ]
}
