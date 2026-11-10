// Every state of every screen, drawn from the example with no server: the
// states gallery shows them side by side, and the screenshot tests compare each
// with how it looked.

export type State = {
  /** A name for its screenshots: `debrief-small`. */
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
    // kelve's screens under its header (Shell).
    { name: 'home', title: 'Home: a check going under your agent’s name, Rust’s track, and Teach Rust next', path: '#/example/home', phone: true },
    { name: 'home-held', title: 'Home: a part held, better in 3 of 4, and the track filling', path: '#/example/home?as=held', phone: true },
    { name: 'home-flat', title: 'Home: a part that changed nothing, one heading and one sentence', path: '#/example/home?as=flat' },
    { name: 'home-no-session', title: 'Home: nothing doing kelve’s jobs, and the command to start it, on lines that never wrap', path: '#/example/home?as=no-session', phone: true },
    { name: 'home-quiet', title: 'Home: the jobs session gone quiet, and how to go on', path: '#/example/home?as=quiet' },
    { name: 'home-three', title: 'Home: three Rust parts hold, ready for a verified score', path: '#/example/home?as=three' },
    { name: 'home-score', title: 'Home: a verified score, on the top line and the timeline, with Also SQL', path: '#/example/home?as=score' },
    { name: 'home-many', title: 'Home: one track, and the rest of the skills on one quiet line', path: '#/example/home?as=many', width: 1280 },
    { name: 'home-first-held', title: 'Home, the first afternoon: it held, and Meet your agent', path: '#/example/home?as=first-held' },
    { name: 'home-met', title: 'Home after meeting your agent, with its name', path: '#/example/home?as=met' },
    { name: 'home-new', title: 'Home: someone new, nothing yet', path: '#/example/home?as=new' },
    { name: 'home-attention', title: 'Home: kelve’s hook gone, opening settings to put it back', path: '#/example/home?as=attention' },
    { name: 'first-run-question', title: 'The first run: the first question, on the latest Rust commit, and where it goes', path: '#/example/q/1?as=first' },
    { name: 'first-run-passed', title: 'The first run: the latest commit isn’t one kelve can score, so the latest Rust work', path: '#/example/q/1?as=first-passed' },
    { name: 'first-run-jobs', title: 'The first run, answered: start your agent on kelve’s jobs, with Copy', path: '#/example/q/1?as=first-answered' },
    { name: 'first-run-checking', title: 'The first run: the jobs session ticked over, checking the part', path: '#/example/q/1?as=first-checking' },
    { name: 'first-run-sign-in', title: 'The first run: Claude Code couldn’t sign in for a check’s runs, so a token from claude setup-token, once', path: '#/example/q/1?as=first-sign-in' },
    { name: 'first-run-none', title: 'The first run: none of the recent work can be scored, said plainly', path: '#/example/first-run?as=none', phone: true },
    // The one-question loop (boards LoopHandOver, LoopGoDeeper, PartHintsAsk).
    { name: 'q', title: 'The hand-over question: what the agent did, the question, and the draft from your correction', path: '#/example/q/7', phone: true },
    { name: 'q-choice', title: 'The hand-over question with no correction: drafted from the agent’s reason', path: '#/example/q/1?as=choice' },
    { name: 'q-lines', title: 'The hand-over question: its lines, opened beside', path: '#/example/q/7', clicks: ['a function that calls itself over read_dir'] },
    { name: 'q-taken', title: 'The hand-over question: the draft taken with Tab, in the agent’s ink', path: '#/example/q/7?as=taken' },
    { name: 'q-own', title: 'The hand-over question: your own words', path: '#/example/q/7?as=own' },
    { name: 'q-part', title: 'Answered: a part of Rust, checked unasked, and One more', path: '#/example/q/7?as=part', phone: true },
    { name: 'q-more', title: 'One more: the next question, from another pile', path: '#/example/q/7?as=more' },
    { name: 'q-stopped', title: 'Stopped: what was added and its check, nothing waiting', path: '#/example/q/7?as=stopped' },
    { name: 'q-asked', title: 'One question under a part too short to act on: your agent drafting its answer', path: '#/example/q/7?as=asked' },
    { name: 'q-asked-draft', title: 'One question under a part too short to act on: its draft', path: '#/example/q/7?as=asked-draft' },
    { name: 'q-writing', title: 'The hand-over question: while your agent writes it', path: '#/example/q/7?as=writing' },
    { name: 'q-none', title: 'Work with nothing worth a question', path: '#/example/q/7?as=none' },
    { name: 'deeper', title: 'Going deeper in Rust: its best question, what you corrected', path: '#/example/teach/rust', phone: true },
    { name: 'deeper-taken', title: 'Going deeper in Rust: the draft taken', path: '#/example/teach/rust?as=taken' },
    { name: 'deeper-part', title: 'Going deeper in Rust: answered, and One more', path: '#/example/teach/rust?as=part' },
    { name: 'deeper-more', title: 'Going deeper in Rust: the next, a choice made often', path: '#/example/teach/rust?as=more' },
    { name: 'deeper-stopped', title: 'Going deeper in Rust: stopped', path: '#/example/teach/rust?as=stopped' },
    { name: 'debrief', title: 'A debrief: the summary, and what you corrected', path: '#/example/debrief/1' },
    { name: 'debrief-small', title: 'A debrief of one line you changed', path: '#/example/debrief/2', phone: true },
    { name: 'debrief-large', title: 'A debrief of 86 files, with a fair place to stop', path: '#/example/debrief/3' },
    { name: 'debrief-going', title: 'A debrief: going through it, what’s past a line each', path: '#/example/debrief/1?as=going' },
    { name: 'debrief-teach', title: 'A debrief: writing what you’d teach, in the page', path: '#/example/debrief/1?as=writing-on' },
    { name: 'debrief-look', title: 'A debrief: asking your agent, in the page', path: '#/example/debrief/1?as=asking' },
    { name: 'debrief-explain', title: 'A debrief: an idea explained, in the page', path: '#/example/debrief/1?as=going', clicks: ['Thundering herd'] },
    { name: 'debrief-find', title: 'A debrief: finding a file or a name in the code, with ⌘P', path: '#/example/debrief/1?find=ret' },
    { name: 'debrief-uses', title: 'A debrief: the places a name is, as a list to step through', path: '#/example/debrief/1?file=src/retry.rs&uses=should_retry' },
    { name: 'debrief-elsewhere', title: 'A debrief: a file the work didn’t change, at a name defined in it', path: '#/example/debrief/1?find=get', clicks: ['function in src/http.rs'] },
    { name: 'debrief-notebook', title: 'A debrief: back on a choice, with a question answered', path: '#/example/debrief/1?as=notebook&at=a5' },
    { name: 'debrief-stop', title: 'A debrief: a fair place to stop', path: '#/example/debrief/1?as=stop' },
    { name: 'debrief-ending', title: 'A debrief: what you taught, to send', path: '#/example/debrief/1?as=ending', phone: true },
    { name: 'debrief-nothing', title: 'A debrief with nothing to teach, and why', path: '#/example/debrief/1?as=nothing' },
    { name: 'debrief-since', title: 'A debrief of what’s new since you read the last one', path: '#/example/debrief/1?as=since' },
    { name: 'debrief-writing', title: 'A debrief, your agent writing it', path: '#/example/debrief/1?as=writing' },
    { name: 'debrief-queued', title: 'A debrief, waiting while your agent is busy', path: '#/example/debrief/1?as=queued' },
    { name: 'debrief-failed', title: 'A debrief your agent couldn’t write', path: '#/example/debrief/1?as=failed' },
    { name: 'debrief-sent', title: 'Sent to your agent: what happens next', path: '#/example/debrief/1?as=ending', clicks: ['Send to your agent'], phone: true },
    { name: 'debrief-sent-read', title: 'A debrief sent, read again', path: '#/example/debrief/1?as=sent' },
    { name: 'debrief-sent-checking', title: 'Sent: checking what it taught, a part at a time', path: '#/example/debrief/1?as=sent-checking&sent', phone: true },
    { name: 'debrief-sent-checked', title: 'Sent: what the check found, and what it opens', path: '#/example/debrief/1?as=sent-checked&sent' },
    { name: 'change', title: 'The viewer at full width, each choice beside its lines', path: '#/example/debrief/1?wide=1&file=src%2Fretry.rs', phone: true },
    { name: 'handover', title: 'Work with no debrief: the same viewer', path: '#/example/handover/1' },
    { name: 'change-yours', title: 'The viewer: the line you changed after handover', path: '#/example/debrief/1?wide=1&file=src%2Fargs.rs' },
    { name: 'skills', title: 'Skills: the list by name, open on the first, written in place, each part’s state beside it (Skills)', path: '#/example/skills', phone: true },
    { name: 'skills-empty', title: 'Skills: none yet (SkillsEmpty)', path: '#/example/skills?as=empty', phone: true },
    { name: 'skill', title: 'A skill, written in place, with what each part’s check found beside it (Skills)', path: '#/example/skills/rust' },
    { name: 'skill-verdicts', title: 'A skill with a part of each of the six verdicts, one no longer sent, and one cut off mid-sentence', path: '#/example/skills/rust?as=verdicts' },
    { name: 'skill-project', title: 'A project’s skill', path: '#/example/skills/12' },
    { name: 'skill-suggested', title: 'A suggested skill, made only if you say so (SkillSuggested)', path: '#/example/skills/suggested/41', phone: true },
    { name: 'skill-ask', title: 'One question under a part that changed nothing, its draft faint, opened from home at the part (PartHintsAsk)', path: '#/example/skills/rust?part=2' },
    { name: 'skill-ask-drafting', title: 'One question under a part that changed nothing, your agent drafting its answer', path: '#/example/skills/rust?as=drafting&part=2' },
    { name: 'skill-check-offer', title: 'Three new parts, and one Check for the skill, which checks them again', path: '#/example/skills/rust?as=confirm' },
    { name: 'skill-check-waiting', title: 'Three new parts waiting for your agent: nothing’s started', path: '#/example/skills/rust?as=waiting' },
    { name: 'skill-check-no-agent', title: 'Three new parts waiting, with no agent connected', path: '#/example/skills/rust?as=no-agent' },
    { name: 'skill-check-running', title: 'Your agent checking three new parts, the runs done so far (CheckRunning)', path: '#/example/skills/rust?as=running' },
    { name: 'skill-check-comparing', title: 'The runs done, your agent comparing them', path: '#/example/skills/rust?as=comparing' },
    { name: 'skill-check-quiet', title: 'Your agent took the check and went quiet: waiting again', path: '#/example/skills/rust?as=quiet' },
    { name: 'skill-new', title: 'Writing a new skill, in place', path: '#/example/skills/new' },
    { name: 'first-skill', title: 'Choosing what your agent gets better at first', path: '#/example/agent/first' },
    { name: 'agent-new', title: 'Your agent, new: its look, and one skill’s track with none holding yet', path: '#/example/agent?as=new' },
    { name: 'agent-one-holds', title: 'Your agent: every skill a row with its track, one part holding in each', path: '#/example/agent?as=one-holds' },
    { name: 'agent-three-hold', title: 'Your agent: three parts hold in Rust, ready for a verified score', path: '#/example/agent?as=three-hold', phone: true },
    { name: 'agent-pays-subscription', title: 'Getting a verified score: what pays first, a Claude subscription, then the model, your agent’s first', path: '#/example/agent?as=pays-subscription' },
    { name: 'agent-pays-openai', title: 'Getting a verified score paid with an OpenAI key: GPT models, run in Codex', path: '#/example/agent?as=pays-openai' },
    { name: 'agent-pays-openrouter', title: 'Getting a verified score paid with an OpenRouter key: nearly every model, by family, filtered', path: '#/example/agent?as=pays-openrouter', phone: true },
    { name: 'agent-filtering', title: 'Getting a verified score: the models filtered as you type, an open model run in OpenCode', path: '#/example/agent?as=filtering' },
    { name: 'agent-goes', title: 'Getting a verified score: exactly what goes, the parts that hold as one skill', path: '#/example/agent?as=pays-subscription', clicks: ['See exactly what goes'] },
    { name: 'agent-running', title: 'Your agent: the verified run going, with real progress and what it runs as', path: '#/example/agent?as=running' },
    { name: 'agent-score', title: 'Your agent: a score arrives, its agent, model and month, and a page offered', path: '#/example/agent?as=score', phone: true },
    { name: 'agent-page-address', title: 'Your agent: giving it a page, its address your name, chosen in place', path: '#/example/agent?as=score', clicks: ['Give your agent a page'] },
    { name: 'agent', title: 'Your agent with its page live: each score a row, a model a row, Copy image, Save image, On your page', path: '#/example/agent', phone: true },
    { name: 'agent-sign-in', title: 'Signing in to kelve.ai, over Your agent', path: '#/example/agent?as=sign-in' },
    { name: 'agent-address', title: 'Choosing your page’s address: one you can have', path: '#/example/agent/address' },
    { name: 'agent-address-taken', title: 'Choosing your page’s address: someone has it, others offered', path: '#/example/agent/address?as=taken', phone: true },
    { name: 'agent-look', title: 'Changing how it looks: the characters, a drawing asked for, and a part your agent drew', path: '#/example/agent/look', phone: true },
    { name: 'agent-look-hat', title: 'Changing how it looks: the robot’s hats, with the one your agent drew', path: '#/example/agent/look', clicks: ['Hat'] },
    { name: 'agent-look-colours', title: 'Changing how it looks: its colours, and the background', path: '#/example/agent/look', clicks: ['Colours'] },
    { name: 'score-running', title: 'A verified run going, task by task', path: '#/example/agent/score/2', phone: true },
    { name: 'score-paused', title: 'A verified run paused for the Claude plan’s limit', path: '#/example/agent/score/4' },
    { name: 'score-address', title: 'A verified score, shared at an address chosen in its sentence', path: '#/example/agent/score/1?as=no-page' },
    { name: 'score-shared', title: 'A verified score, shared on your page and at its own link', path: '#/example/agent/score/1', clicks: ['Share'] },
    { name: 'score-unclear', title: 'A score with no clear difference', path: '#/example/agent/score/3' },
    { name: 'score-priming', title: 'A verified score that a placebo skill would mostly have matched', path: '#/example/agent/score/7' },
    { name: 'score-regressions', title: 'A verified score with tasks made worse, at a cost', path: '#/example/agent/score/8' },
    { name: 'score', title: 'Your agent: a verified score', path: '#/example/agent/score/1' },
    { name: 'settings-agent', title: 'Settings: your agent, the agents connected, debriefs and the skills folder', path: '#/example/settings/agent', phone: true },
    { name: 'settings-account', title: 'Settings: account, signed in, with a page and a key kept', path: '#/example/settings/account' },
    { name: 'settings-account-going', title: 'Settings: account, with a verified run going', path: '#/example/settings/account?as=going' },
    { name: 'settings-account-out', title: 'Settings: account, signed out', path: '#/example/settings/account?as=signed-out', phone: true },
    { name: 'settings-account-waiting', title: 'Settings: account, finishing signing in in the browser', path: '#/example/settings/account?as=signing-in' },
    { name: 'settings-account-delete', title: 'Settings: account, deleting it asked once more', path: '#/example/settings/account', clicks: ['Delete'] },
    { name: 'settings-checks', title: 'Settings: skill checks, when they run, how many a week, and the token kept for them', path: '#/example/settings/checks' },
    { name: 'settings-reading', title: 'Settings: reading, how code and text look, and the ideas you know', path: '#/example/settings/reading' },
    { name: 'settings-privacy', title: 'Settings: privacy, what leaves, counts and deleting everything', path: '#/example/settings/privacy' },
    { name: 'settings-about', title: 'Settings: about, this kelve and where its docs are', path: '#/example/settings/about' },
    { name: 'welcome', title: 'Meet your agent, once its first part holds: three looks, a name, Done', path: '#/example/welcome', phone: true },
    // Every control the screens are built from.
    { name: 'kit', title: 'Controls: buttons, choices, fields, chips, the character and markdown with notes beside it', path: '#/example/kit', phone: true },
    { name: 'kit-dialog', title: 'Controls: a dialog over the page', path: '#/example/kit?as=dialog' },
    { name: 'kit-toast', title: 'Controls: a toast', path: '#/example/kit?as=toast' },
  ]
}
