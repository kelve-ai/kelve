# The persona: how it's stored and given

A persona is what kelve keeps of the person's answers: a short list of rules of how they think, each resting on the answers and corrections that made it, given to their agent through kelve's hook at the moments it applies. In the code a rule is a record. It's the only thing kelve gives the agent: while a persona of theirs is on and has an active record, the hook gives records; with none on, it gives nothing. Everything else the hook does carries on either way: counting a rule said again, the reminder to hand work over, and the session log. Skills an older kelve kept stay on disk, untouched, and are never given.

A persona is private. It lives in kelve's store, is never written to a file, and never leaves the computer. The command line never reads it.

## What's stored

A record (`core::persona::Record`) has two kinds of part: what's said to the agent, and what's used only to find it.

| Part | What it holds | Used for |
|---|---|---|
| `said` | The person's answer, as they gave it. Never changed | Quoted to the agent, kept so a better model can expand it again |
| `about` | The question, what the agent did, a few lines of the change | Kept beside it |
| `rule` | One sentence: what to do, when, and the exception | Said to the agent, first |
| `why` | The reason, when they gave one | Said with the rule |
| `example` | What the agent did and what they wanted instead | Said at the tool it's about |
| `scope` | Everywhere, one repository, or a kind of file. Starts where the answer was given | Finding it, first |
| `triggers` | File patterns, a tool pattern and a command pattern | Finding it at a tool |
| `check` | A pattern that shows it's about to be broken: a regular expression over what an edit writes to one of its files, or over a command. Kept only when it was proven on the work it came from; often none | Giving it when it's about to be broken, and telling whether it held |
| `situations` | Plain sentences of when it would come up | Finding it in what the person asks |
| `when` | When the agent is given it, in a plain sentence: "When your agent adds or updates a Rust dependency" | Telling the person, never the agent |
| `group` | The heading kelve put it under, named as a way of thinking ("Adding things", "When to ask"). The person never files it | Showing the rules together |
| `whose` | The person's words, as they wrote or changed it, or kelve's wording of their answer | Showing whose it is |
| `expansion` | Written by kelve's model, waiting for it, or kept plain, in the person's words | Showing how far it's got |
| `state` | Active, superseded by another record, or retired. Never overwritten | Only active records are given |
| `used` | Times sent, times the person had to say it again, when last sent; times it held and was broken after a tool call its check was about, and of those, times after the session had been given it twice; when it was last broken or said again | Showing which records aren't working, and which come first as a session starts |

The store has `personas` (a name, a kind, `work`, `fun` or `placebo`, and whether it's on), `persona_records`, an FTS5 table over each record's rule, situations and reason (`persona_text`), `persona_given`, what each session was given, when, how, in which repository and after how many of its tool calls, `persona_outcomes`, what came of each tool call for each rule it was about, held or broken, by the call's id, `persona_inputs`, each answer, correction or rule of the person's as they gave it, with what it was about, and `persona_rests`, which inputs each rule rests on (`crates/store/migrations/0102_persona.sql`, `0105_answers_kept.sql`, `0111_persona_checks.sql`, `store::persona`). One `work` persona is made, on, the first time a record is kept; the person can make others, and one is on at a time. A placebo is never given in the person's own sessions. Rewording a record makes a new one and marks the old one superseded by it; the new one rests on what the old one did.

The person's answers come in through `server::expand::take` (below). Other parts of kelve read the rules that could apply to a folder with `server::persona::active`.

## From an answer to rules

`server::expand::take(app, AnswerIn)` takes an answer as the person gave it, with what it was about: the question, if there was one; the decision in the log, with what the agent decided and the paths it didn't take; the work handed over; the repository; the files; and a few lines of the change. It keeps the answer at once, in the persona that's on, and keeps an `expand@2` job for kelve's own model (`server::model::OWN`, `core::instructions`). With no key for kelve's model, the answer waits, kept, and the page shows it as waiting. A correction on a decision log, or an answer to one of its questions, comes in this way without anyone asking: `server::answers::expand_waiting` passes each on once, with its decision, the hand-over's files, a few lines of the change, and the commands and tools its trace shows, as it's kept (the `v2.answers` job), when a key is given, and from the pipeline's sweep. With no key, they wait on the log's side, as given.

The model is given the answer and its work, fenced, the groups the persona has, and its rules. It answers with one or more lines, each a rule in one sentence in the person's voice (what to do, when, and the exception; "Don't X; do Y" for a correction), their reason only if they gave one, an example from the work, when it's given, its group (an existing one where one fits, so groups stay few), its triggers, and three to five situations; and, only where the work plainly shows the thing the rule is against, a check: a pattern, whether it looks at what an edit writes (and in which files) or at a command, and what the person wanted instead. Or it says the answer says the same as one of their rules, by its number, and the answer is added to what that rule rests on.

kelve's guard checks every line in code before it's kept (`core::expand::check`): no command, crate, path, file name, flag or number in a rule, its reason or its example that's in neither the answer nor its work; no reason the person didn't give; every trigger parses and matches the work (a file it touched, a command in it, a tool it used); a rule it says is the same is one of the persona's, active. What fails goes back to the model once, with why. If what comes back fails too, the answer is kept as a plain rule made only of the person's words, given at the start of each session where it was said and when what they ask matches it, so nothing they said is lost.

A check is kept only when it's safe and proven (`core::expand::check_of`, `core::persona::Check::prove`): its pattern compiles under the `regex` crate within a small size limit and is at most 200 characters; it fires on what the agent did in the work the answer was about, the lines its change wrote for an edit, or the commands it ran; and it doesn't fire on what the person wanted instead, where the line says what that was and the answer or the work bears it out. An edit's check looks only in files that match the work's. Otherwise the rule is kept with no check: a check is never a reason to send the answer back. A rule the person writes or changes by hand gets a check the same way when the answer it rests on has work to prove it against, and none otherwise; changing a rule's words drops its old check until one is proven for the new.

Each rule starts narrow: where the answer was given, its repository, or everywhere for an answer from no repository. Only the person widens it.

## Editing the rules

Through `/api/persona`, signed in on this browser only, never the agent:

| Route | What it does |
|---|---|
| `GET /persona?persona=` | A persona, the one that's on unless named: its rules, every state, the newest first, each with whose words, its group, when it's given, the decision and hand-over it came from, the inputs it rests on, how often it was sent and said again, how often it held and was broken, and, when it isn't working, the sentence that says so; and the answers still waiting for kelve's model |
| `POST /persona/records/{id}/reword` | Changes a rule's words: the new words are the person's, given at once, found as before while kelve's model writes how they're found again (`expand@2`, with the rule kept exactly as written). Says what the agent is now told, and when |
| `POST /persona/rules` | Adds a rule in the person's words, everywhere, given at once; kelve's model writes when else to give it and its group |
| `POST /persona/records/{id}/retire` | Removes a rule: kept, never given again |
| `POST /persona/records/{id}/scope` | Widens or narrows where a rule applies |
| `POST /persona/try` | Trying a moment: a situation, a file or a command, in a repository. The rules that would be given and at which moment, chosen by the stage's own code (`core::persona::stage`), and how much of the start's room their lines take. It keeps nothing and counts nothing |
| `GET`, `POST /persona/personas`; `POST /persona/personas/{id}/rename`, `/on` | The person's personas, each with its rules and the repositories it was given in; making one, renaming one, and saying which is on |

## Where a decision log starts and ends

Nothing your agent did goes into two logs, and nothing is sent to kelve's model twice.

- **What a hand-over takes.** kelve keeps, for each of your agent's sessions and each folder handed over, how far its events have been taken into a log (`session_taken`). As a hand-over's log is first found, it takes what hasn't been taken, and marks it taken (`server::trace::take`, kept in `log_windows`): from the session that handed over, everything up to the end of the turn it handed over in; and from any other session of your agent that worked in the same folder (the repository or worktree handed over), everything up to the hand-over. So work done over two or three sessions shows once, in one log, when it's handed over. A session's work in another folder is never taken: a tool call that changes a file elsewhere, or one made while the agent was elsewhere, stays for that folder's own hand-over.
- **Handing over again.** The same work handed over again joins its log and takes only what's new since. Each hand-over's stretch is read on its own, so what was found before is never sent again or found again: kelve's model reads only the new stretch, and its decisions are added to the same log. A piece kelve's model has read is kept under its hand-over and its place, so a retried job or a restart mid-way never sends it twice.
- **Nothing new.** When the change is the same as the one last handed over for that work and no session has changed a file in that folder since it was last taken, the hand-over costs nothing: kelve asks for no account, makes no call to its model, and tells the agent the work is already in kelve and nothing has changed. A fresh session that only looks and hands over the same work gets the same answer.
- **Close together.** A hand-over of work whose log is still being found waits: kelve asks for no second account, and takes it in one more pass once the first is done, with the account already asked for.
- **Before kelve kept this.** A session with nothing taken yet, from before this kelve, starts where it last handed anything over (at the person's next message after it, when that came first), or at its start. Its older events have no folder, so they're only ever taken for the session that handed over.
- **Subagents.** A subagent's work comes with the call that started it (`engine::transcript::read_with_subagents`): Claude Code keeps each subagent's transcript beside the session's, in `<session>/subagents/agent-<id>.jsonl`, with `agent-<id>.meta.json` naming what it was asked (`description`), its type and the call (`toolUseId`); without the meta file, the call's result names the subagent (`toolUseResult.agentId`). kelve's hook logs a subagent's own tool calls with its id (`agent_id`). In the trace, a subagent's events sit together just after its call, as a stretch of their own. Codex's subagents aren't read: its docs don't say how they're kept.
- **What one hand-over costs.** The session's own work is read in at most two pieces, the newest; a longer trace's older requests are laid out as stages in code, with no decisions, and the log says so. Each subagent with at least three tool calls in a request that's read gets one call of its own, at most four, for at most three decisions, each hanging under the decision that started it; the rest of their work is laid out as stages. The calls run side by side, three at a time, with the instructions cached. A request that was only a go-ahead or a short answer ("Yes", "Decide later") isn't a request of its own: what follows is read with the request before it. A request gets at most seven decisions in all. What it cost, in tokens, is kept with each job and shown with the log (`tokens`).
- **What it did.** Each decision carries up to five plain steps built in code from the events it cites ("Ran `cargo test --all`", "Edited `src/lib.rs`", "Read 3 files"), each with whether it failed (`did`).
- **Your words.** Your messages are shown and sent without the agent's harness markup (reminders, command and hook wrappers), with "(pasted text)" where you pasted something in (`core::trace::said`); the log gives each request whole and as its first sentence or two (`said`, `saidShort`).
- **The reminder.** kelve's hook reminds your agent to hand over once, as its turn ends, for work it changed since it last handed it over; never after a commit, a push or a pull request.

## The screens

The web app is the loop and nothing else (`web/src/screens/loop`, boards `Ways`, `LogA`, `AskA`, `DecideA`, `CompareB` and `CompareA`). Home is the one page: the header has no places, only kelve's name, which leads home, Settings (S) and light or dark, each a quiet word: nothing on a loop screen is a bordered button, Settings included. The docs are in Settings, About. Until kelve's own model has a key, home says one thing: that kelve needs one, with the way to Settings (↵). Any other address, an older kelve's among them, goes home. Settings has kelve's model, the agents connected and kelve starting yours for comparisons, reading, privacy and about.

- **Home** shows the work handed over last (`GET /api/log`): "Look over what it decided" (↵) and "or answer its three questions" (Q), and once, quietly, how many times it followed the person's rules. While the log is found, it says so. Under it, the personas (`GET /persona/personas`), a line each: its name, how many rules it has, and which is on. 1 to 9 open one; N makes a new one, named in place (`POST /persona/personas`). ↵ still opens the log.
- **The decision log** (`#/log/<handover>`): the person's requests as anchors, as plain words with any harness tags and markup taken out, two lines at most until they ask for all of it; one line a decision, and only a handful worth a look in each request: a mismatch (red), one they corrected, one a question waits on, one that followed a rule (green, the one extra colour) or went against an instruction, then ones that could have gone either way. The rest fold into "and five smaller ones", which ↵ opens; a request with none worth a look is one faint line. A subagent's decisions sit one step in, under the decision that handed it the work, with its few words beside the first. The joining line has a column of its own, so no words touch it. Where you are is the soft band a rule in focus has on a persona's page; red is only for a mismatch. Opened, a decision shows what the agent did, up to five short lines in the code face with a failed one marked (`did`), then one sentence (the mismatch, the rule it followed, or why), then its paths not taken. Typing corrects it; ↵ on the empty line says it was right. After a correction, their words and one grey line: what their agent will now be told, once kelve's model has written the rule (read from the rules' inputs).
- **The questions** (`#/log/<handover>/questions`): one at a time, each with only the decision it's about, one line and its paths not taken, never the person's message; then the question, large, written to fifteen words at most, and the line to answer in. L opens the log at that decision and Esc comes back to the question; S skips; at the end, ↵ goes back to the log where they left it.
- **A persona** (`#/persona/<id>`, and `#/decide` for the one that's on): its name as the title, typed over to rename it (K from the first rule reaches it, or a click; `rename`), and, when it isn't on, one quiet action to turn it on (O; `on`). Then kelve's headings, each rule a sentence. ↵ opens a rule to the words that made it; typing over it changes it; A adds one; ⌫ removes one, asked once in the page. A rule they've had to say again says so in red. After a change, one grey line says what their agent is now told (`told`).. Empty, it shows its name and the way to add a rule (A, or ↵). While it's on, one quiet line leads to comparing. Esc goes home.
- **Comparing** (`#/compare`): the past task and how many runs it is, then how far they've got; one difference at a time, ← or → to pick and S for the same, both ways before anything is revealed; then the two logs where they differ, with tokens and turns, and under a pick against one of their rules, ↵ to change it on the persona that's on.

Keys work as everywhere in kelve: a letter alone where nothing's being written, ⌥ and the letter while writing, and the key shows faintly only beside what's in focus. Every action also has a click. The screens refetch on `persona`, `debriefs`, `asks` and `comparisons` events.

## Choosing, in code

The stage chooses in plain code over the records (`core::persona::choose`): no model, no embeddings and no network, so the hook answers in milliseconds.

1. Scope first: the repository the agent works in, the file and its kind.
2. Then triggers, at a tool: a file pattern on the file, or the tool and command patterns.
3. Then words, at the person's message: SQLite's text search finds the records sharing a word with what they asked, and kelve keeps only those where at least two words of one situation, the rule or the reason are in what was asked, and they make up at least a third of that sentence. Below that, nothing is sent.
4. Ordered, at the person's message and at a tool, by how well what was asked matches, then the records the person had to say again most, then the newest. As a session starts, within the start's room: those lately broken or said again first (in the last thirty days, the latest first), then those that have held, then the newest.

At most three records at the person's message and two at a tool, each once a session, and nothing when nothing matches. After the agent compacts its conversation, what the session was given is forgotten, and given again as it applies.

Three things bring a record back within a session, and a fourth reaches a session that's already open (`core::persona::stage`):

- **A check fires.** Before a tool call, the hook passes on what the call is about to write (an edit's new text, and what it replaces) or run (the whole command), secrets stripped and clipped to 64 KB, and the stage tests it against the checks of the rules in scope, in one pass, the patterns compiled once in a process. A rule whose check fires is given right then, said as what the person decided and what's about to go against it, with their words and the example, even if the session already had it, twice a session at most. It advises: the hook never blocks, rewrites or refuses a tool call. An agent with no moment before a tool gets the same just after the call, said as what just went against it. The text tested is used for the test and dropped: it's never stored beyond the session log's own clip of a tool's input, never logged, and never leaves the computer.
- **A "don't" comes up again a long way on.** A rule said as what not to do whose trigger fires thirty tool calls, from the session log, after the session was last given it, is given again whole, twice a session at most.
- **After a compaction**, as above.
- **A rule made while a session is open** reaches it at its next message: the rules in scope made since the session started that it hasn't had are given, one line each, before the usual choosing. Where the agent's hook has no session start, the start's lines that come with each moment carry them already.

At a tool, three whole at most: those whose check fired first, then those chosen, then a "don't" again.

## What's said, and when

| Moment | What kelve says |
|---|---|
| The session starts, and after a compaction | The records in scope, one line each, the rule only, while they fit in about 1,500 characters |
| The person's message | Up to three records that match what they asked: the rule, the reason and their words |
| Before a tool, where the agent takes text there; otherwise after it reads or edits a matching file, or runs a matching command | Up to two records whose triggers match, with the example too; first, up to two whose check fires on what the call writes or runs, as what's about to go against them (or just went); and a "don't" a long way on, again |
| The person's message, in a session open when a rule was made | That rule, one line, first |

Each is said as fact about the person, calmly, with the reason, never as a command: a word in capitals for emphasis is said plainly, and secrets are stripped (`core::persona::say`). kelve's MCP instructions say once what those lines are: decisions the person made, theirs, to be followed unless what they've just asked says otherwise. Each agent's own limit on what a hook adds still holds (`core::hook::Agent::most`).

Where an agent's hook can't speak as a session starts, the lines come with its first message or tool instead. Which moments each agent has (`core::hook`, 11 November 2026):

| Agent | Session start | Message | Before a tool | After a read or edit | After compaction |
|---|---|---|---|---|---|
| Claude Code, Codex | Yes | Yes | Yes | Before a tool instead | Yes |
| Qwen Code, Qoder | Yes | Yes | Yes | Before a tool instead | Yes |
| Factory Droid | Yes | Yes | No | Yes | Yes |
| Gemini CLI | Yes | Yes | No | Yes | No |
| Cursor, GitHub Copilot | Yes | No | No | Yes | No |
| Kiro | No | Yes | No | Yes | Yes |
| Augment | No | No | No | Yes | No |
| Antigravity | No | No | No | Yes, at its next model call | No |

## Learning from what happens

Each record counts the times it was sent. When the person corrects their agent in a session that was given a record, and what they said says that record again (`core::persona::said_again`), it counts as said again: a record the person still has to repeat isn't working. No model ever rewrites a record by itself.

A record with a check counts what came of each tool call it was about, once the call has happened (`core::persona::outcomes`), where the session had been given it: broken when its check fires on what the call wrote or ran; held when it doesn't and the record's triggers matched the call. A warning given for that very call doesn't count as having been given before it. Each outcome is kept with the call's id (`persona_outcomes`) and counted on the record. A record broken after the session had been given it twice counts as ignored, and, like one said again, isn't working: the reader's view says so in one sentence (`notWorking`), "Given 6 times. Your agent still went against it twice." or "Given 6 times. You still had to say it again once.", beside how often it held and was broken (`held`, `broken`).

In the decision log, a decision whose events include a tool call after which a rule held follows that rule, where kelve's model didn't say it followed one (`core::decisions::follows_held`): that's the decision drawn with a green dot.

## Runs with a set of records

A check's or comparison's run is given records the way a run is given a part: through a file in the run's folder that kelve's hook reads, without reaching kelve (`check_runs::give_records`, `kelve-hook.json`). The hook chooses and says them with the same code as the person's own sessions, at the same moments, checks and all: a check firing before a tool, or after it where the agent takes nothing before one, what came of each call, a "don't" again thirty calls on, and the start's order. It keeps what it gave each session, how many tool calls it made and the calls after which a rule held in the run's temporary folder (`core::persona::RunSession`), and the run's decision log takes the rule that held from there, as a person's own does. An empty set is the run with nothing; the person's records, or a placebo's, are the others. A repository's records apply to the run's own copy. A run never reads the person's live persona. How a comparison uses them is below.

## Comparing

Whether a persona works is tested by redoing a past task three ways, twice each: with nothing, with the person's persona, and with a stand-in's records (persona-loop-design.md, section 6; `core::compare`, `server::compare`, `crates/store/migrations/0104_comparisons.sql`). The person picks blind between the runs' decisions, then sees which run was which.

**The task** (`compare::eligible`). From the past tasks checks use, handed over or from git history. Never one whose hand-over fed any record of the persona, one handed over in the same session as one that did, or one whose kept work is the same. At least one active record must apply to it, by the stage's own choosing code: at the person's message, its request, and at a tool, each file its change touched. Its change must be small enough to redo in minutes: at most 12 files and 600 lines. Those done after the records they test come first, then those more records apply to, then the smallest. Each comes with why it qualifies. When none does, kelve says so, and never falls back to a task it learned from.

**The stand-in** (`stand_in@1`, kelve's own model). A persona of kind `placebo`, never on, made for each comparison. The model is told only how many records the person's persona gives the runs, how long each one's rule and reason are, and the kinds of work the task involves, and writes as many sensible, specific rules for that kind of work, each about as long. Code checks the count, the lengths, and that none holds a secret or a path. It's never shown as the person's, and never given outside a comparison.

**The runs** (`compare::run_all`), through the check runs' machinery and the person's yes at set-up, which covers comparisons: the person's own agent, started headless in its own sandbox on a fresh copy of the task's starting commit each time, the same agent and model for all six, with every skill file taken out of the copy. Each is given its set of records through kelve's hook, from a file beside the run (`check_runs::give_records`): none, the records the persona had as the comparison started, or the stand-in's. A run never reads the live persona. Claude Code is asked for reasoning summaries in the run's own settings; where there are none, that's normal. Its last step builds the change and runs the tests. A run that wasn't signed in, couldn't start its sandbox, ran past 40 minutes, didn't finish or whose change didn't build is said plainly and doesn't count. With neither run with the persona counting, or no run to compare against, the comparison stops and says so. The runs are kept in an order chosen at random, so nothing in a run's id or folder says what it was given; progress says how far they've got without saying which is which. Starting one says first how many runs it takes.

**Each run's log**, made as a hand-over's is: its transcript read and reduced, with the request as its first event; `decisions@2` on kelve's own model, with the run's change and the records the hook gave it; the same checks; then settled. A run whose log can't be found doesn't count.

**Pairing** (`pair@1`, kelve's own model). The finished runs' decisions, each with an id (`r2d3`), the runs numbered at random, grouped by what they're about, each group's ways the decisions that chose alike, the way `git range-diff` pairs commits. Code checks every id was given and none is in two places. Then, for each pair of arms, the persona against nothing and against the stand-in (`core::compare::pair_arms`): the same in both; different; or made by one side only. A difference counts only when it holds in every run of both arms, and anything else is "varies between runs", shown and never asked about. With one run of an arm left, a difference holds in that one: `repeats` says so. Each difference on the persona's side carries the record its run followed, when its log says it followed one.

**The blind picks.** Each pair of arms shows its runs as Run 1 and Run 2, an order chosen at random and kept, as two decision logs in the log's own shapes with their decisions paired. At each difference the person picks the decision they prefer, or says they're the same to them. Until they've finished picking both ways, nothing in any response says which run had their persona, no decision says which record it followed, and tokens and turns are withheld: the persona's runs are the same in both pairs, so revealing one would give the other away. Then the reveal, both ways: which run had their persona, how many differing decisions they preferred from each, the tokens and turns each side took on average, and for each pick the record that caused the difference. A pick for the side without their persona is kept against that record, for the persona's page (`compare::against(app, record)`).

**The summary** (`compare::summary`). Across finished comparisons: of the decisions that differ and that the person chose between, the share they preferred from their persona's run, against nothing and against the stand-in, and in how many tasks the persona's run won the majority. There's no pass mark in the code: that's the person's to set.

The reader's API, for the person signed in on this browser only: `GET /api/comparisons` (the tasks, best first, why each qualifies or why none does, how many runs it takes, and why one can't start now), `POST /api/comparisons` (start), `GET /api/comparisons/summary`, `GET /api/comparisons/<id>` (how far it's got), `GET /api/comparisons/<id>/nothing` and `/stand-in` (the two logs and their pairs), `POST /api/comparisons/pairs/<pair>/pick` with `{ "run": 1 }` or `2`, `POST /api/comparisons/pairs/<pair>/same`, and `POST /api/comparisons/<id>/<against>/finish`.
