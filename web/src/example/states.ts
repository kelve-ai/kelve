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
    // kelve's screens under its header (Shell).
    { name: 'home', title: 'Home: kelve checking a part under your agent’s name, Rust’s track, and Teach Rust next', path: '#/example/home', phone: true },
    { name: 'home-held', title: 'Home: a part held, what showed it, and the track filling', path: '#/example/home?as=held', phone: true },
    { name: 'home-flat', title: 'Home: a part that changed nothing, one heading and one sentence', path: '#/example/home?as=flat' },
    { name: 'home-no-session', title: 'Home: nothing doing kelve’s jobs, and the command to start it, on lines that never wrap', path: '#/example/home?as=no-session', phone: true },
    { name: 'home-quiet', title: 'Home: the jobs session gone quiet, and how to go on', path: '#/example/home?as=quiet' },
    { name: 'home-sign-in', title: 'Home: a check waiting for Claude Code’s command line to be signed in, with the command to copy', path: '#/example/home?as=sign-in', phone: true },
    { name: 'home-stopping', title: 'Home: a check stopped, its runs still ending', path: '#/example/home?as=stopping' },
    { name: 'home-three', title: 'Home: three Rust parts hold, ready for a verified score', path: '#/example/home?as=three' },
    { name: 'home-score', title: 'Home: a verified score, on the top line and the timeline, with Also SQL', path: '#/example/home?as=score' },
    { name: 'home-many', title: 'Home: three tracks, and the rest of the skills on one quiet line', path: '#/example/home?as=many', width: 1280 },
    { name: 'home-first-held', title: 'Home, the first afternoon: it held, and Meet your agent', path: '#/example/home?as=first-held' },
    { name: 'home-met', title: 'Home after meeting your agent, with its name', path: '#/example/home?as=met' },
    { name: 'home-new', title: 'Home: someone new, nothing yet', path: '#/example/home?as=new' },
    { name: 'home-attention', title: 'Home: kelve’s hook gone, opening settings to put it back', path: '#/example/home?as=attention' },
    { name: 'first-run-question', title: 'The first run: the first question, on the latest Rust commit, and where it goes', path: '#/example/q/1?as=first' },
    { name: 'first-run-passed', title: 'The first run: the latest commit isn’t one kelve can score, so the latest Rust work', path: '#/example/q/1?as=first-passed' },
    { name: 'first-run-jobs', title: 'The first run, answered: start your agent on kelve’s jobs, with Copy', path: '#/example/q/1?as=first-answered' },
    { name: 'first-run-checking', title: 'The first run: the jobs session ticked over, checking the part', path: '#/example/q/1?as=first-checking' },
    { name: 'first-run-sign-in', title: 'The first run: a check had to run Claude Code apart, and it couldn’t sign in there, so a token from claude setup-token, once', path: '#/example/q/1?as=first-sign-in' },
    { name: 'first-run-needs', title: 'The first run: Claude Code’s command line isn’t signed in, so the check waits, with the command that signs it in', path: '#/example/q/1?as=first-needs' },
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
    { name: 'q-held', title: 'Its check came back: changes what your agent does, in the skills page’s words', path: '#/example/q/7?as=held' },
    { name: 'q-not-enough', title: 'Its check came back: not enough yet, said as the skills page says it', path: '#/example/q/7?as=not-enough' },
    { name: 'q-let-go', title: 'The first question let go with Esc: the next one offered, and Esc again goes home', path: '#/example/q/7?as=let-go' },
    { name: 'q-agent-stopped', title: 'Your agent stopped before it wrote its question: ask it again', path: '#/example/q/7?as=agent-stopped' },
    { name: 'q-asked', title: 'One question under a part too short to act on: your agent drafting its answer', path: '#/example/q/7?as=asked' },
    { name: 'q-asked-draft', title: 'One question under a part too short to act on: its draft', path: '#/example/q/7?as=asked-draft' },
    { name: 'q-looking', title: 'A ? line in the answer: your agent looking into it, on the line under, the caret before it', path: '#/example/q/7?as=looking' },
    { name: 'q-looking-waiting', title: 'A ? line in the answer, with no jobs session: waiting for your agent to look into it', path: '#/example/q/7?as=waiting' },
    { name: 'q-found', title: 'A ? line in the answer: what your agent found, faint under it, its sources kept, Tab and Esc', path: '#/example/q/7?as=found', phone: true },
    { name: 'q-found-taken', title: 'What your agent found, taken with Tab: in its ink, yours to change', path: '#/example/q/7?as=found-taken' },
    { name: 'q-asked-found', title: 'A ? line under a part: what your agent found, faint, in the part’s answer', path: '#/example/q/7?as=asked-found' },
    { name: 'q-writing', title: 'The hand-over question: while your agent writes it', path: '#/example/q/7?as=writing' },
    { name: 'q-none', title: 'Work with nothing worth a question', path: '#/example/q/7?as=none' },
    { name: 'deeper', title: 'Going deeper in Rust: its best question, what you corrected', path: '#/example/teach/rust', phone: true },
    { name: 'deeper-taken', title: 'Going deeper in Rust: the draft taken', path: '#/example/teach/rust?as=taken' },
    { name: 'deeper-found', title: 'Going deeper in Rust: a ? line, and what your agent found, faint under it', path: '#/example/teach/rust?as=found' },
    { name: 'deeper-part', title: 'Going deeper in Rust: answered, and One more', path: '#/example/teach/rust?as=part' },
    { name: 'deeper-more', title: 'Going deeper in Rust: the next, a choice made often', path: '#/example/teach/rust?as=more' },
    { name: 'deeper-stopped', title: 'Going deeper in Rust: stopped', path: '#/example/teach/rust?as=stopped' },
    { name: 'deeper-empty', title: 'Going deeper in Rust: nothing to ask, said in a line, with the way home', path: '#/example/teach/rust?as=empty' },
    { name: 'handover', title: 'Work with no question: the viewer at full width', path: '#/example/handover/1' },
    { name: 'handover-yours', title: 'The viewer: the line you changed after handover', path: '#/example/handover/1?file=src%2Fargs.rs' },
    { name: 'handover-find', title: 'The viewer: finding a file or a name in the code, with ⌘P', path: '#/example/handover/1?find=ret' },
    { name: 'handover-uses', title: 'The viewer: the places a name is, as a list to step through', path: '#/example/handover/1?file=src/retry.rs&uses=should_retry' },
    { name: 'skills', title: 'Skills: the list by name, open on the first, written in place, each part’s state beside it (Skills)', path: '#/example/skills', phone: true },
    { name: 'skills-empty', title: 'Skills: none yet (SkillsEmpty)', path: '#/example/skills?as=empty', phone: true },
    { name: 'skill', title: 'A skill, written in place, with what each part’s check found beside it (Skills)', path: '#/example/skills/rust' },
    { name: 'skill-verdicts', title: 'A skill with a part of each of the six verdicts, each saying what it was checked with, one no longer sent, and one cut off mid-sentence', path: '#/example/skills/rust?as=verdicts' },
    { name: 'skill-project', title: 'A project’s skill', path: '#/example/skills/12' },
    { name: 'skill-suggested', title: 'A suggested skill, made only if you say so (SkillSuggested)', path: '#/example/skills/suggested/41', phone: true },
    { name: 'skill-ask', title: 'One question under a part that changed nothing, its draft faint, opened from home at the part (PartHintsAsk)', path: '#/example/skills/rust?part=2' },
    { name: 'skill-ask-drafting', title: 'One question under a part that changed nothing, your agent drafting its answer', path: '#/example/skills/rust?as=drafting&part=2' },
    { name: 'skill-ask-found', title: 'One question under a part: a ? line, and what your agent found, faint under it', path: '#/example/skills/rust?as=found&part=2' },
    { name: 'skill-check-offer', title: 'Three new parts, Check Rust, which checks them again, and Teach Rust under it', path: '#/example/skills/rust?as=confirm' },
    { name: 'skill-check-waiting', title: 'Three new parts waiting for your agent to say what to look for: nothing’s started', path: '#/example/skills/rust?as=waiting' },
    { name: 'skill-check-no-agent', title: 'Three new parts not started: kelve doesn’t start your agent for checks, and how to let it', path: '#/example/skills/rust?as=no-agent' },
    { name: 'skill-check-sign-in', title: 'Three new parts waiting for you: Claude Code’s command line isn’t signed in, with the command to copy and Check again', path: '#/example/skills/rust?as=sign-in' },
    { name: 'skill-check-running', title: 'kelve checking three new parts, the runs done so far (CheckRunning)', path: '#/example/skills/rust?as=running' },
    { name: 'skill-check-comparing', title: 'The runs done, kelve comparing them', path: '#/example/skills/rust?as=comparing' },
    { name: 'skill-check-stopping', title: 'The check stopped, its runs still ending: Stopping the runs', path: '#/example/skills/rust?as=stopping' },
    { name: 'skill-new', title: 'Writing a new skill, in place', path: '#/example/skills/new' },
    { name: 'agent-new', title: 'Your agent, new: its look, and one skill’s track with none holding yet', path: '#/example/agent?as=new' },
    { name: 'agent-one-holds', title: 'Your agent: every skill a row with its track, one part holding in each', path: '#/example/agent?as=one-holds' },
    { name: 'agent-three-hold', title: 'Your agent: three parts hold in Rust, ready for a verified score', path: '#/example/agent?as=three-hold', phone: true },
    { name: 'agent-pays-subscription', title: 'Getting a verified score: what pays first, a Claude subscription, then the model, your agent’s first', path: '#/example/agent?as=pays-subscription' },
    { name: 'agent-pays-openai', title: 'Getting a verified score paid with an OpenAI key: GPT models, run in Codex', path: '#/example/agent?as=pays-openai' },
    { name: 'agent-pays-openrouter', title: 'Getting a verified score paid with an OpenRouter key: the Claude and GPT models kelve.ai runs, by family, filtered', path: '#/example/agent?as=pays-openrouter', phone: true },
    { name: 'agent-filtering', title: 'Getting a verified score: the models filtered as you type, a GPT model run in Codex', path: '#/example/agent?as=filtering' },
    { name: 'agent-goes', title: 'Getting a verified score: exactly what goes, the parts that hold as one skill', path: '#/example/agent?as=pays-subscription', clicks: ['See exactly what goes'] },
    { name: 'agent-running', title: 'Your agent: the verified run going, with real progress, what it runs as, and Cancel', path: '#/example/agent?as=running' },
    { name: 'agent-stopped', title: 'Your agent: a verified run kelve.ai couldn’t finish, why, and Try again', path: '#/example/agent?as=stopped' },
    { name: 'agent-score', title: 'Your agent: a score arrives, its agent, model and month, and a page offered', path: '#/example/agent?as=score', phone: true },
    { name: 'agent-page-address', title: 'Your agent: giving it a page, its address your name, chosen in place', path: '#/example/agent?as=score', clicks: ['Give your agent a page'] },
    { name: 'agent-page-taken', title: 'Your agent: giving it a page, an address someone has, others offered', path: '#/example/agent?as=taken', phone: true },
    { name: 'agent-not-now', title: 'Your agent after Not now: the score a row, Give your agent a page beside its look, and Score Rust on another model', path: '#/example/agent?as=not-now' },
    { name: 'agent', title: 'Your agent with its page live: each score a row, a model a row, Copy image, Save image, On your page', path: '#/example/agent', phone: true },
    { name: 'agent-sign-in', title: 'Signing in to kelve.ai, over Your agent', path: '#/example/agent?as=sign-in' },
    { name: 'agent-way-in', title: 'Your agent: the way in to its look is the character itself, lifting as it’s pointed at, with its key (AgentEditorWardrobe)', path: '#/example/agent', hovers: '.ya-look' },
    { name: 'agent-areas', title: 'Your agent: what kelve can score, an area a line, one to start a skill for and two coming', path: '#/example/agent?as=areas', phone: true },
    { name: 'agent-look', title: 'Changing how it looks: the wardrobe, open, with its page and a shared score beside the shelves (AgentEditorWardrobe)', path: '#/example/agent/look', phone: true },
    { name: 'agent-look-1280', title: 'Changing how it looks, on a laptop', path: '#/example/agent/look', width: 1280 },
    { name: 'agent-look-waiting', title: 'Changing how it looks: asked, waiting for your agent', path: '#/example/agent/look?as=waiting' },
    { name: 'agent-look-no-session', title: 'Changing how it looks: asked, with nothing doing kelve’s jobs, and the command to start it', path: '#/example/agent/look?as=no-session', phone: true },
    { name: 'agent-look-drawing', title: 'Changing how it looks: your agent drawing three to choose from, three places at the front of the shelf', path: '#/example/agent/look?as=drawing' },
    { name: 'agent-look-arrived', title: 'Changing how it looks: three new things on the shelf, marked New', path: '#/example/agent/look?as=arrived', phone: true },
    { name: 'agent-look-on', title: 'Changing how it looks: one of the new ones put on, kept, with Undo in the corner, and the line about it', path: '#/example/agent/look?as=arrived', clicks: ['Wizard hat, bent'] },
    { name: 'agent-look-didnt-fit', title: 'Changing how it looks: what your agent drew came out too big, said plainly, with Ask again', path: '#/example/agent/look?as=didnt-fit' },
    { name: 'agent-look-didnt-fit-plain', title: 'Changing how it looks: what your agent drew didn’t fit kelve’s grid some other way', path: '#/example/agent/look?as=didnt-fit-plain' },
    { name: 'agent-look-by-hand', title: 'Changing how it looks: by hand, hearts and wheels put on from their shelves', path: '#/example/agent/look', clicks: ['Hearts', 'Wheels'] },
    { name: 'agent-look-surprise', title: 'Changing how it looks: Surprise me, from every shelf at once, with Undo', path: '#/example/agent/look', clicks: ['Surprise me'] },
    { name: 'agent-look-mood', title: 'Changing how it looks: a mood, Pleased, wearing what your agent made', path: '#/example/agent/look', clicks: ['Wizard hat', 'Star eyes', 'Pleased'] },
    { name: 'agent-look-character', title: 'Changing how it looks: a whole character your agent drew, on, with its page and score showing it', path: '#/example/agent/look', clicks: ['Crab'] },
    { name: 'agent-look-no-score', title: 'Changing how it looks, before any score or page: where its scores will go', path: '#/example/agent/look?as=signed-out' },
    { name: 'settings-agent', title: 'Settings: your agent, the agents connected, questions and the skills folder', path: '#/example/settings/agent', phone: true },
    { name: 'settings-account', title: 'Settings: account, signed in, with a page and a key kept', path: '#/example/settings/account' },
    { name: 'settings-account-going', title: 'Settings: account, with a verified run going', path: '#/example/settings/account?as=going' },
    { name: 'settings-account-out', title: 'Settings: account, signed out', path: '#/example/settings/account?as=signed-out', phone: true },
    { name: 'settings-account-waiting', title: 'Settings: account, finishing signing in in the browser', path: '#/example/settings/account?as=signing-in' },
    { name: 'settings-account-delete', title: 'Settings: account, deleting it asked once more', path: '#/example/settings/account', clicks: ['Delete'] },
    { name: 'settings-checks', title: 'Settings: skill checks, kelve starting your agent for them, the model they check with, when they run, how many a week, and the token kept for them', path: '#/example/settings/checks' },
    { name: 'settings-checks-sign-in', title: 'Settings: skill checks waiting for Claude Code’s command line to be signed in, with the command to copy', path: '#/example/settings/checks?as=sign-in' },
    { name: 'settings-reading', title: 'Settings: reading, how code and text look', path: '#/example/settings/reading' },
    { name: 'settings-privacy', title: 'Settings: privacy, what leaves, counts and deleting everything', path: '#/example/settings/privacy' },
    { name: 'settings-about', title: 'Settings: about, this kelve and where its docs are', path: '#/example/settings/about' },
    { name: 'welcome', title: 'Meet your agent, once its first part holds: three looks, a name, Done', path: '#/example/welcome', phone: true },
    // Every control the screens are built from.
    { name: 'kit', title: 'Controls: buttons, choices, fields, chips, the character and markdown with notes beside it', path: '#/example/kit', phone: true },
    { name: 'kit-dialog', title: 'Controls: a dialog over the page', path: '#/example/kit?as=dialog' },
    { name: 'kit-toast', title: 'Controls: a toast', path: '#/example/kit?as=toast' },
  ]
}
