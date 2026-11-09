# Skills from your work, and proof they make your agent better

Status: proposal, 4 November 2026. Much of it is now built. It replaces the earlier proposal for debriefs and briefs.

## The idea, in short

Everyone gets the same agent. What one person knows that it doesn't is what makes theirs better than anyone else's. A standard agent is that same agent, as it comes from its provider, with nothing the person has taught it. kelve turns that into skills your agents use, and proves they work.

1. **You work with your agent as usual.**
2. **kelve catches what you know that your agent didn't:** what you correct while it works, what you change after it hands over, and the calls it made that nothing told it how to make.
3. **A debrief** says what your agent did, in a few sentences that lead to the code, then goes through how it went about it: what you corrected, and each choice it made, one at a time, with its question for you. What you teach goes into your skills, in your own words, and nothing else does.
4. **Your skills are updated.** They're standard skill files, private to you, and every agent you use gets them.
5. **Each part is checked.** A part that changes nothing is dropped, and one your agent still gets wrong is reworded.
6. **kelve puts it to the test.** It runs your agent with your skills against a standard agent. You see the gain on your own work, and you can get a verified score to share.

People don't do this to understand their agent's work. They do it because it makes their agent better, and because they can show it. Understanding is still there: to make a skill better, you have to know more. The debrief and the research behind it are how you get there.

## What we know already

**The first experiment** (6 tasks, 30 runs, judged blind; details below) found:

- A personal brief works. Briefed runs beat standard runs in 23 of 24 head-to-heads, with about 44% fewer decisions the person would change.
- A generic skill doesn't. A popular "best practices" skill did no better than nothing.
- Taste nobody wrote down isn't picked up. Only what's caught and written down helps.
- Untested lines are dead weight. 7 of 19 lines in the brief changed nothing, because the agent already did them.

**From research:**

- Skills (`SKILL.md`, agentskills.io) are read by most agents. They're the format to use.
- Skills often don't trigger: agents fail to load them when they'd help. kelve's hook and MCP server get the right skill to the agent at the right moment.
- The best skills come from real expertise: corrections, review, what changed and why. Generic ones come out vague.
- Testing a skill, with and without it, is common. Making skills from a person's own work, for every agent they use, with their say on each line, isn't. Nobody gives a person a verified score of their agent against a standard one.
- **Most skills change nothing.** In [SWE-Skills-Bench](https://arxiv.org/abs/2603.15401), most public skills made no difference to whether the work passed: 39 of 49 in its first version. The few that helped supplied a step the agent otherwise skipped. Those that hurt carried fixed paths that overrode the task, or a whole reference where the task needed one corner of it.
- **Short beats complete, and the agent's own skills hurt.** In [SkillsBench](https://www.skillsbench.ai/blogs/skillsbench-1-1), compact and standard-length skills added 19 to 22 points; comprehensive ones, under 1. Two or three skills in play helped most, four or more about half as much. Skills the agent wrote itself before working made it worse, by 8 to 12 points.
- **Agents pick worse from many similar skills.** [Choosing among skills](https://arxiv.org/abs/2601.04748) holds up to a point, then falls sharply, and similar skills are the main cause, more than how many there are.
- **An open-source tool that makes skills from sessions** shows what to avoid: its agent judges its own work, every piece of work must land in some skill, a skill can't be split, and nothing checks for near-duplicates before making a new one.

## How it works

### 1. kelve catches what you know

Three sources, all already within kelve's reach:

- **What you tell your agent while it works.** kelve's hook already runs as you send each message, in most agents: not yet in Cursor, Copilot, Augment or Antigravity, where your edits still count. When a message corrects the agent ("use a loop here", "that should exit 1"), kelve keeps it, with what the agent had just done. A message that asks for something new, a feature or a question ("How can we make fewer debriefs?"), isn't a correction unless it also says no to what was just done ("No, after five failures, not three").
- **What you change after it hands over.** kelve already sees your agent hand over its work in kelve. Now kelve also records what it handed over. When you commit, kelve compares: what you changed in the agent's work is the clearest sign of what you know. Only your own edits count: a commit another agent's session made, or made while another was working in that repository, and any file an agent's hook saw it write, are agents' work, not yours.
- **Calls it made that nothing told it how to make.** The `debrief` job lists the choices in how it went about the work that no skill or project instruction covered, where you can teach it.

What you correct and what you change each become a **candidate**: one proposed line for a skill, with its evidence (the message or the edit) and the skill it belongs in. A new job, `learn`, turns corrections and edits into candidates. Your agent takes it like any other job. A candidate waits in your next debrief, to teach or leave, and never goes in a skill by itself.

### 2. The debrief

**You teach a skill at a time** (board DebriefPerSkill, `server::teach`). Your agent writes a debrief as it hands each piece of work over, as below, but you don't go through them one by one. Every choice waiting in them is gathered by the skill it would go in, and home's next thing is that skill: **Teach Rust** (↵), with any other skill waiting a line under it ("Teach Tests. One choice."). Its page, at `teach/<skill>`, goes a choice at a time:

- **Above, small and plain:** "Rust, 1 of 3"; one line on what your agent did since you last taught it, which opens to each piece of work (**Show**); the agent's question, about a habit that holds in any project in that kind of work; one line of why, whose links open the code beside; and two or three ways to take, a line each, numbered, the one the agent took marked **What I did**, with where it's seen in your code. `1`, `2` or `3` takes one: it starts the sheet, in your words, ending "because ", for the why to be yours.
- **Below, the sheet:** the skill's own page, larger, past a rule. It's headed with the skill's file, `rust/SKILL.md`, then its last parts, faint; then the part, a heading and a body: the heading the agent suggests, which you can change, then what's new. A part left hanging, as on "because" with nothing after, is asked to be finished first. Once it goes in, the top of the page says it was sent, and how its check stands, in the same colours as everywhere. **Everything new on the sheet goes into the skill as it is:** what you write, a question you asked (its `?` left off) and what your agent wrote or found under it, grey until you change it. Delete what you don't want first. So you can ask your agent to write for you: "? Write the example" lands an example on the sheet.
- **`⌘↵` adds it** (**Add to Rust**): the sheet becomes a part of the skill, in its section, under its heading, exactly as written, at once; no job rewrites it. The page turns to the next choice, with one line saying where the last went. There's no going back to it here: home's timeline has **Undo** for what was added today, and the choice waits again. **Not now** (`⌥L`) puts a choice off until tomorrow.
- **When nothing's left:** "That's Rust for now.", and the next skill, ↵.
- **A skill you haven't got yet** starts on its first sheet: "New skill", with its name and a line on what it's for, as the agent would set it up, and it's made when you add the sheet. The first skill is the kind of work you picked; later, a choice that fits none of your skills comes as a new one the agent names ("Start a Tests skill").
- **Someone new** picks what their agent gets better at first on home, before anything else: "What should I get better at first?", with the kinds of work kelve saw in their latest work, and its pick marked. Picking it asks for the first debrief of that latest work at once ("Rust, first. I'm going through your latest work…"), then home says **Start your Rust skill**.
- **Each skill is a pile** the agent adds to as it works: its choices, and what the person corrected while it worked or changed after it handed over, with their own words already written in as the start of the rule. The agent chooses the pile, by what it's about, not the kind of file that was open, and a short heading; it never rewrites their words, and nothing goes into a skill until they add it. A question or a request is never a correction.
- **Home** names the pile to go through next ("Teach Rust ↵"), and the others on one line under it, each with its number ("Also SQL 1 [2] Start Tests [3]"): a number makes that pile the next. What checks found comes first ("Look again at your Rust parts"). The meter beside the agent has a bar for each part of the first skill, in the colour of what its checks found.
- **The timeline** keeps its lines and pixel icons: what the agent added to which pile ("Added 2 choices to Rust"), each part added, with **Undo**, and each check. There are no debriefs of a piece of work on home, and work with nothing to teach adds nothing to it.

The debrief of each piece of work, below, is still kept, and its page is at `#/debrief/<id>`; home no longer leads there.

It opens when your agent hands over its work. It's one document, with the code on its facing side, built to read the same way for a one-line fix and for a change to 86 files. It doesn't ask you to review anything: it's about how your agent went about the work, because that's where you can teach it.

1. **What it did,** in at most three sentences, whose phrases lead to the code. Nobody is asked to judge it.
2. **What you corrected and changed:** what you told your agent while it worked, and your edits after it handed over. Each asks "Only here, or every time?". Unanswered ones come back in the next debrief.
3. **How it went about it,** where skills come from: each choice, one at a time, moving down the document, such as why this library, data structure, migration, table or technology. Each is one markdown page: your agent's question as its heading, a line of why, and up to three ways into a rule (a mistake it makes, a default, a step it skips), in its ink. You write under them, and can change or delete anything on the page. What it finds when you ask it something lands there too, as text. Only what's yours, written or changed, is taught.
4. **A part of your skills it didn't follow** is one of the things you go through too: "Was I right not to?"
5. **The ending:** **What you taught me**, with which skill each went in; your questions; what you had no view on; what happens next, and that what you corrected and didn't teach comes back in your next debrief; **Send to your agent** (`s`), or **Done with this** if nothing was taught; then **What held from your skills**, each part it followed, with what shows it.

Wanting the work changed isn't part of a debrief. You tell your agent, and that correction comes to your next debrief to teach.

On a long debrief there's a fair place to stop: past what your first skill is about, or after the three that matter most. **Go on**, or **Leave them**: nothing is taught from them, and the work doesn't change. When there's nothing to go through, the debrief says so, with **Ask what else I chose** (`w`).

**The first one comes straight away.** The first time you say "Open kelve", kelve looks for your agent's latest work, where it is, in the projects Claude Code worked in lately (the five it last began a session in, from the names of its folders under `~/.claude/projects`, never what's in them), and in the git repositories beside and under those, worked in within the fortnight, since a session begun in one project often works in another (the five latest, from folder names and git's own files), read from git without running anything: what isn't committed yet, or the latest commits, as many as stay a few minutes' reading, and never a whole branch against its base. Setup opens kelve straight away. Once you've picked what your agent gets better at first, the first debrief starts by itself, of that latest work: your agent writes it up in about a minute, saying it wrote it afterwards, from the code, and where it can't tell why. Before you've picked, your agent says to pick, and home lists the work to start from, each with its project. While the agent writes it, home offers the example. With nothing found, home offers the example, as it does for anyone new.

It works for any work kelve reads as text: code, docs, config, copy. Images, spreadsheets and other files kelve can't read as text are listed, but not shown, for now.

#### The page you write on

Under each question is a page of the same live markdown as anywhere you write: go back and change any line, undo, headings, lists, code. Enter is a new line. The question and the line you're writing on are held high up, about a third of the way down the window, and what's above scrolls up out of the way.

- **Going on.** `⌘↵` (Ctrl+Enter elsewhere) goes on. It teaches everything you wrote, or only the words you've selected, and the rest stays as your notes. Nothing written means no view, and on a correction, **Only here**.
- **Asking.** On a choice, a line starting with `?` turns red, because it's an action: finishing it asks your agent, which is a `research` job for when it next works, and you carry on writing. The answer lands under the question as markdown in your agent's ink: text of yours to keep, change or delete. Once it's there, it's never put back, so what you delete stays deleted. A choice can have as many questions as you like. **Never mind** calls one off, and its job goes too.
- **Ideas.** On a choice, clicking an idea in the words asks about it in your notes, and says what it is under that line, with **Explain it in this code** and **I know this**.
- **What your agent suggested** can't be taught until you've changed it to your own words. **Start from what I'd do**, under an answer, begins from it.
- **Yours.** What you write on a choice stays with that choice in its debrief, in the page. It's kept by the choice's title, so it outlives the debrief being rewritten or sent. What you write on a correction or a part of a skill is kept as you write too. They're in no job's material and go to no service: only a question you ask, and what you teach, go to your agent.

#### Going back

What's past shrinks to one line each, with what you said. Click the line (hover says Edit), or `⌥↑` or `[`, to go back and change it. `⌘↵` keeps the change, Esc leaves it as it was, and either returns you to where you were. Rows on the ending open the same way. kelve remembers how far you got.

The foot of the page has what `⌘↵` will do, **End here** (`e`), **Only here** on a correction (`o`) and **Change skill: name** (`k`). While writing, letters take Option (`⌥`, Alt elsewhere). Digits don't work with Option.

#### Teaching your agent

You write markdown, with code blocks, and lines you select in the code can drop in as a block (`i`). Your words go into a skill exactly as you wrote them. Your agent's `learn` job only gives them a heading and a place.

- **Where it goes.** The foot of the page says **Change skill: Rust**, and goes through your skills and a new one.
- **Long lessons.** Over 20 lines, the opening stays in `SKILL.md`, and the whole goes in `references/`, so what the agent reads every time stays short.
- **Code blocks.** A block's file label shows on the page, and isn't written to the skill.

#### The code beside it

One viewer shows the code, on the debrief's facing pane, at three distances: **These lines** (`1`), for what you're on; **Whole file** (`2`), with what's as before folded and each choice where it is; and **All files** (`3`), in their folders. **Full width** (`f`) shows the files beside it. It has no Previous and Next in a debrief, because the document goes on by itself. Drag its edge to change its width, or use `-` and `=`. Phrases in the prose lead to their lines. One link is live at a time, the one you're on, or one you've rested on for a moment, with one thread to its lines, which come level with it. A jump to code far away is a short fade, not a scroll. Every button on the code has a key, shown on it.

The code can be explored as an editor would. **⌘P** (Ctrl+P elsewhere) finds a file or a name by a few of its letters: the change's files first, then the names defined in it and in the rest of its repository, then the repository's other files. **⌘-click** a name, or select it and press `d`, to go to where it's defined; `u` lists every place it's used, by file, to step through with `[` and `]`. `b` comes back. The rest of the repository is read from git as it was at the commit the work was handed over on, with its secrets masked, and nothing in it is run (`server::code`). A definition is a line that looks like one in its language, and a use is the name as a whole word (`core::names`), so the list says it's found by the name.

The address says what you're looking at, so it can be reloaded and shared: `#/debrief/17?file=src/retry.rs&lines=28-31&wide=1`. An old `#/change/<id>` leads there. Work with no debrief opens the same viewer as a whole page, `#/handover/<id>`, with **Debrief it**.

#### When there's a debrief

**A debrief is for a piece of work, not for every change.** A piece of work is what you asked for, from your request until your agent hands it back as done.

- **Your agent hands over once, when it has finished what you asked.** It hands the work over in kelve, as it does today, at the end of its turn: not after each edit, and not when it stops to ask you something.
- **kelve decides whether it's worth a debrief, not the agent.** It decides from the change itself, and only from what no debrief has covered yet: kelve keeps which commits each debrief was of, and each file's patch in them, by patch id as `git patch-id` reads it, so work merged, cherry-picked or rebased onto another branch is the same work. Merging branches that were debriefed adds nothing, and work handed over against a far base, such as `origin/v2`, is only what's new. What isn't committed is new until a debrief has seen the same patch. A debrief is due only when what's new is teachable, with likely choices in it:
  - your agent says it decided something, or weighed one way against another ("rather than", "could have"), as its handover is asked to, and it isn't a choice it says was yours, or one it named before in the same work;
  - or it adds a library to a project, as a dependency.

  Size alone is never a reason, nor new files, nor a new command. None is due for merges, syncs or reverts; files a tool wrote or generated, screenshots and images; renames, moves and formatting; a version bump; when your messages already said exactly what to write; or when nothing new changed ("It's all in a debrief already"). Nothing of them shows on home: they add to no pile.
- **Your agent writes it straight away, while it remembers why.** When kelve answers its handover with a debrief job, the agent writes it before it hands back to you. It has every choice and its reasons in mind now; later, it would have to work them out again from the code.
- **One piece of work, one debrief.** Work on one branch of a repository, from any session and any of its worktrees, within a working day, goes into the debrief you haven't sent yet. When what's new has something to teach, your agent brings that debrief up to date; when it doesn't, the debrief covers it without being written again. Worktrees on different branches stay apart until they're merged, and then the merge adds nothing.
- **Once you send it, it's closed.** Work handed over after that goes after it, as "Since you read it", only when what's new has a choice worth teaching; otherwise nothing new appears.
- **You choose how often,** in settings: **For work worth one** (the default), **For every handover**, or **Only when I ask**. To ask, use **Debrief it** on home, or tell your agent "debrief this".

#### Once a day

Teaching a skill at a time (above) takes the place of the day's debrief: home no longer offers **Debrief today's work** in the evening. What follows is how the day's sitting worked, and its page is still at `debrief/today`, for now.

Debriefs come as they're ready, and in the evening what's still waiting comes together, as one (`core::sitting`, `server::sitting`).

- **As they're ready, then once in the evening.** Each debrief is offered on home as it's ready, as before: the rules above keep them few, one for work worth teaching, rolled together by project, branch and day. From 5pm (`KELVE_EVENING_HOUR`), with debriefs from more than one piece of work still waiting, home's next thing becomes **Debrief today's work**: "5 choices I made in 3 pieces of work, the best first." It gives no time: it can be long, and you stop whenever you like. **Not today** (`x`) puts it off until tomorrow. Not on your first day, until you've sent a debrief.
- **Its top is plain.** It says how many pieces of work and where: "Three pieces of work in fetch." Each choice below says which work it came from and leads to its lines.
- **Today's debrief is the debrief page,** at `debrief/today`, with the code beside it. Its choices come from every debrief waiting, the most worth teaching first, and a line over each names the work it came from. Its top says you can stop whenever you like: the rest won't pile up.
- **The most worth teaching first,** ranked in plain code, so it can be said why: what you corrected comes before the agent's own calls, then parts of your skills it didn't follow, then calls it says were yours; a choice with a question of its own, one about more lines, one in the kind of work your agent is getting better at first, and one new today rank higher; one a part of your skills says already ranks lower. The same choice in more than one piece of work ranks higher still.
- **The same choice in two pieces of work is one,** with both pieces' code beside it: the agent's calls whose questions share most of their words, in the same kind of work, from different debriefs.
- **Teaching is the same as in a debrief.** What you teach is kept in the debrief the choice came from, under the same key. Its end is a debrief's end: sending it sends each debrief you taught something in, or went through all of, to the same learning, and then offers to check what it became.
- **What isn't reached fades** after three days: it's only in its debrief, which home's timeline still opens. One still worth teaching may come back once, ranked with new choices, never alone and never as a backlog. Nothing counts or says what you didn't reach.

#### How your agent works with kelve

kelve never starts your agent. It works through what your agent already has: kelve's hook, its MCP tools, and your skills.

**On its own, your agent:**
1. gets your skills as it works, through the hook;
2. hands over finished work, once;
3. writes the debrief, when one is due.

**From kelve, you can ask it for more.** Each becomes a job that waits for your agent:

| In kelve | What your agent does |
|---|---|
| A line starting with `?`, on a choice | Researches the question, and answers under it |
| **Explain it in this code**, under an idea you asked about, or a term in the prose elsewhere | Writes a short explanation of an idea |
| **Send**, with what you taught | Gives your words a heading and a place in your skills |
| **Check it**, on a skill | Redoes past tasks with and without the part, only once you've started it, because it costs runs |
| **Make me a part**, on your agent | Draws a part or a character |

**When it does them:** jobs wait until your agent finishes what it's doing: as it hands back, kelve's hook gives it what's waiting, and it does them before going quiet. You can also tell it "do what's waiting in kelve". When nothing else is, home's next thing to do is **Tell me to do kelve's jobs**, saying what waits: "Next time I work, I'll look into your question." If your agent isn't running, nothing is lost: it all waits.

**Home** shows your agent, small, with its status and, beside it, how far what it's getting better at first has come, from what checks found: a bar for each part in its state colour, and "2 of 6 parts hold." Under that is the one thing to do next, written as what you'd do, with a line on what it is and what it costs: ↵ does it, and `x` puts it off until something new comes. With nothing to do, there's no next line, and ↵ does nothing. Then what happened, a day at a time. The next thing is the first of these there is: putting kelve's hook back, a debrief your agent didn't finish, what checks found when a part changed nothing, a skill's pile to go through, two versions of past work to pick between, something taught that goes against a part, new parts to check when checks wait for your yes, the next step for what it's getting better at first, and the jobs waiting for your agent.

Its status is true to what its hook saw, session by session: **Working** from your message, or a tool it used, until its turn ends or it hands work over, and with several sessions, while any works; **Waiting for you** only when something waits on you, a debrief to go through, a check or a run to confirm, a question put to you; otherwise **All set**. An agent whose hook can't say when a turn ends, or that has none, counts as working for two minutes after kelve last heard from it, or while it holds a job it took.

#### The format: plain markdown

Your agent writes the debrief as one markdown file, because markdown is what agents write best. kelve renders it, and adds the page you write on. Nothing in the file is markup that runs: no HTML, no images, and no links except to sources and to lines in the change.

````markdown
---
kelve: debrief/1
title: Retry failed downloads with a growing wait
---

## What it did

When a download fails because of the network or the server, fetch now
[tries again, up to 5 times](src/retry.rs:12-30), waiting longer each time.

## How it went about it

### Write the waiting by hand, with no retry library
- lines: src/retry.rs 12-30
- rests on: Exponential backoff
- skill: rust
- ask: When does a retry crate earn its place over a loop by hand?
- way: a loop by hand, under a screenful [as here](src/retry.rs:12-30)
- way: a retry crate, whenever one does the job
- way: look in the manifest for one first
- heading: Crates or code by hand
- section: How you like it

**I wrote the waiting by hand**, [20 lines](src/retry.rs:12-30), rather than add
`backoff`. Next time I'd as likely add the crate. It uses [[exponential backoff]].

### Retry only timeouts and server errors, not 4xx
- lines: src/fetch.rs 59-66
- rests on: HTTP status codes, Idempotence
- skill: rust
- ask: Which failures are worth trying again?
- way: timeouts and server errors only [as here](src/fetch.rs:59-66)
- way: a busy server's 429 too, waiting as it says
- way: every failure, a few times
- heading: Which failures to retry
- section: Watch out for

**Timeouts and server errors often clear up by themselves.** A 4xx
[means the request itself is wrong](src/fetch.rs:59-66), but a 429 means the server is busy.

The question, the ways and the heading are about a habit that holds in any project in that kind of work: kelve sends back a choice whose `ask`, `way` or `heading` names a type, function or constant the change defines, one of its files, a number its code writes, or the project's own name (`core::own`), with what to fix. What was done here goes in the why. A choice that would start a skill the person hasn't got gives `about:`, what it's for, starting "Use when".

## What it used from your skills

- rust: Errors are one enum, with a message for each: followed: [`RetryError`](src/retry.rs:4-9) has a message for each.

## What it rests on

- **Exponential backoff:** waiting longer after each failed try.
````

- **What it did** is at most three sentences on what's different now, for someone who uses it. Nobody is asked to judge it: it's there to say what happened, and to lead to the code.
- **Each choice is a `###` heading under `## How it went about it`,** saying what it chose, as a sentence, followed by a short list of fields, then why, in prose. Your agent chooses the calls most likely to become a rule that changes its next work: where you'd likely have gone another way, where it could as easily have gone the other way, where the same call comes up again, and where a diff shows which way it went. The most likely first. Usually one to three, and none for small work.
  - `lines`: where it is in the change, as a path and line ranges;
  - `could have`: the other ways, each phrased to follow "I could have";
  - `rests on`: the ideas it uses;
  - `skill`: the skill it would go in, by name, when one fits;
  - `ask`, which is required: one question about this case that you can answer in a sentence, whose answer is a rule for next time. The page asks it, and you write under it.
  - `mistake`, `default` and `step`, at least one: each a short question that points toward a rule of that kind, with an example from the change. Your agent points; the rule is yours. The mistake comes first, as rules that say what not to do are the ones that change an agent's work most.
- **Links are required.** kelve sends back a debrief whose What it did, or any choice, has no phrase that leads to its code.
- **What it used from your skills** is one line each: `- skill: part: followed: what shows it`, where the result is `followed`, `not followed` or `didn't apply`.
- **Prose ties to the code.** A phrase about particular lines links to them, `[the rows it draws](src/list.rs:80-99)`, in a file the change touched. An idea from What it rests on is written `[[its name]]`, the first time the prose uses it, so you can ask about it there.
- **kelve turns the fields into the page,** and never shows them as a list.
- **kelve checks the file before it shows it:**
  - every choice's lines exist in the change;
  - every choice has an `ask`, and at least one way into a rule, each a line long;
  - every phrase's link is to a file the change touched;
  - the markdown uses only headings, paragraphs, lists, tables, code, bold, italics, code spans, links to sources, and the phrase links and `[[names]]` above.

  A debrief that fails a check goes back to your agent once, with what to fix. If it fails again, home says so, with **Ask it again**.
- **`## How it works` and `## Decisions` are no longer asked for.** Ones kept from before still read, with their decisions shown as choices.

**While it's written**, the debrief shows what your agent is doing: reading the files, writing it up. If your agent is busy with something else, it says the debrief waits until your agent is free, and that it'll be on home when it's ready. **Once you send it**, its end shows what you taught as the parts of skills it became, with the skill beside it, the new parts marked. Then it offers to find out if they change what your agent does, there and then: **Check them** (⌘↵, or Ctrl+↵), or **Later** (`l`), with the past tasks and runs it takes. Each part says how its check is going as your agent does it, and the end says what it found, and leads to the skill, to rewrite a part in. Before your agent has put what you taught in a skill, the end says it will next time it works. With checks set to run by themselves, it just says your agent will check them when it's next free.

#### Research

A line starting with `?`, on a choice in How it went about it, is a question for your agent.

1. kelve queues a `research` job, holding the choice, its lines of code and the question.
2. Your agent takes it the next time it's free, or straight away if you tell it "Do kelve's jobs".
3. It answers in a fixed shape: a short answer, the ways it compared (each with one thing for it and one against), the one it suggests, and where it looked.
4. The answer lands under the question, in your notes on the choice. Until then, it says your agent will look into it next time it works. On home, the next thing to do is **Read what I found** for that debrief. Research never gets a line of its own on home.
5. From the answer, you can teach your agent, in your own words or starting from what it suggests, or leave it.

The answer is kept with the debrief, in kelve's store.

It answers in markdown too, in a fixed shape:

````markdown
#### What your agent found

Retry **429** too. It means the server is busy, not that the request
is wrong, and it usually says when to come back.

| Option | For | Against |
|---|---|---|
| Leave 429 alone | Nothing to change | A busy server stops the download |
| **Retry 429, as Retry-After says** | Does what the server asked | A few more lines |

**It suggests** retrying 429, waiting at least as long as `Retry-After`.

Sources: [RFC 6585](https://www.rfc-editor.org/rfc/rfc6585), [RFC 9110](https://www.rfc-editor.org/rfc/rfc9110)
````

kelve renders it under the question, with **Start from what I'd do**, **Hide this** and **Take it away**.

#### Explain

Click a term in the prose. On a choice, that asks about it in your notes, and says what it is under that line, and **Explain it in this code** has your agent go further. Anywhere else, it opens where you clicked. Either queues an `explain` job, holding:
- the idea's name;
- the lines in this change that use it;
- what `marks.md` says you already know.

Your agent writes a short explanation in markdown, at most about 200 words, using this change as the example. The explanation appears where you asked, and kelve keeps it, so the same idea isn't explained twice for the same code.

**I know this**, under an explanation, marks the idea as known in `marks.md`, so it's no longer new to you anywhere: in debriefs, in research, or in explanations.


### 3. Your skills

Skills are standard skill folders, following the [Agent Skills format](https://agentskills.io/specification), so every agent that reads skills can use them. There are three kinds, because they reach your agent in different ways:

| Kind | What it holds | How your agent gets it |
|---|---|---|
| **How you like it** | Your defaults for a kind of work: Rust, the words in an app, docs, or everywhere | kelve's hook hands it over whenever your agent touches that kind of work, so it never depends on the agent remembering to load it |
| **How you do something** | A procedure for a task: adding a command-line flag, retrying network calls, releasing a version | Its description says when it applies, and the agent loads it when the task matches, in any language and any project |
| **One project** | What only matters in one repository: its ports, its release script, its odd corners | Kept in the project, in `.kelve/skills/`, so they go with the work when it’s committed, for anyone who works on it |

**One skill is one folder.**

```
rust/
  SKILL.md              what the agent reads every time: short, under 150 lines
  references/
    errors.md           detail it reads only when it needs it
    tests.md
```

`SKILL.md` has the format's front matter (a `name`, and a `description` that says when to use it), then its parts.

**A part is a `###` heading and everything under it, up to the next heading.** The heading is the rule itself, in a few words. Under it go a sentence or two on why, and an example or steps only where they're needed. That's what kelve checks, and what each note in the margin belongs to. To add a part by hand, you write a `###` heading; kelve sees a new part, not checked yet. Anything that isn't under a `###` heading isn't a part: it's shown, but never checked.

Parts sit under at most three sections:

- **`## How you like it`:** your defaults.
- **`## Steps`:** a procedure, in order.
- **`## Watch out for`:** mistakes your agent made before, so it doesn't make them again.

An example goes inside the part it shows. Longer detail goes in `references/`, linked from `SKILL.md`, so the agent loads it only when it needs it.

**The files stay clean.** Where each part came from, and what its checks found, are kept in kelve's store, not in the file. The file is what any agent reads, in any tool.

```markdown
---
name: rust
description: How Sam wants Rust written. Use when reading, writing or reviewing Rust.
---

# Rust

## How you like it

### Errors are one enum, with a message for each
Every way a function can fail is a variant, and Display turns it into a
sentence a person can act on.

### Bad arguments exit 1, the tool's own failures exit 2
So scripts can tell "you called it wrong" from "it broke".

## Watch out for

### Fix clippy warnings, never quiet them
Change the code itself. Never add #[allow] to make a warning go away.

## More

- [Error messages in full](references/errors.md)
```

- **They're yours.** The files are the source of truth. You can edit them, and kelve rereads them.
- **They're private.** They go nowhere but your agents, and, only when you ask for a verified score, kelve's hosted service for that run.

**The skills page** lists skills by name, in one list: a skill can be called anything, and the agent finds it by what it says it's for. One way to edit: the skill is always editable in place, as live markdown, its title and what it's for included, and saved as you type; what's wrong is said in a sentence, and nothing's saved till it's right. Beside each part's `###` line, in the margin, is its state and what its check found; what needs you, such as clearer wording a check found, is above it. A part that does nothing, you delete, as you'd delete any line. One **Check**, for the skill's new parts.

#### What makes a part worth keeping

A part earns its place only if it tells your agent something it wouldn't do on its own:
- a default that isn't the model's;
- a step it skips;
- a mistake it makes.

Everything else is dead weight. It costs reading, and it crowds out the parts that matter.

- **It comes from you.** Skills an agent writes for itself, from what it already believes, make it worse. Every part is what you taught, in your own words: the `learn` job gives it only a heading and a place. From a correction or an edit, it phrases a draft for you to teach as it stands or leave. It never adds what it thinks is good practice.
- **It's general, not a copy of one piece of work.** No paths, names or values from the work it came from. Templates with fixed paths override the task in front of the agent and make it worse. An example from your code is fine, shown as an example.
- **It has three pieces:**
  - a `###` heading that is the rule itself;
  - a sentence or two on why, because an agent that knows why applies a rule in cases the rule didn't name;
  - an example, only where the words aren't enough.

  A procedure is steps in order, ending with how to check it's done.
- **It's checked** (below). A part that changes nothing in two checks is no longer sent to your agent, and is marked so for you to rewrite or delete.

#### How big a skill gets

- **Short beats complete.** `SKILL.md` stays under 150 lines, and kelve checks that in code, not by asking the agent. Detail the agent needs only sometimes goes in `references/`.
- **When a skill reaches its limit,** kelve proposes, in this order:
  1. removing parts that make no difference;
  2. moving long examples into `references/`;
  3. splitting it by when it applies. For example, Rust becomes Rust, plus Rust tests, which the agent gets only when it works on tests.

  A skill is never split by topic alone: two skills the agent always gets at the same moment are one skill.
- **Few skills in play at once.** A handful help most. Many, especially similar ones, and the agent picks the wrong one or none. So defaults never depend on the agent choosing: kelve's hook hands over the one skill for each kind of work. Only procedures are chosen by their description, and kelve keeps their number small.

#### Where something new goes

kelve decides, and the debrief shows its choice as you teach: "Goes in your Rust skill", with a small menu to put it somewhere else, or in a new skill. You never have to choose between making a skill and adding to one. kelve asks three questions, in order:

1. **Is it true only in this repository?** It goes in the project's skill.
2. **Is it steps for one task, and has that task come up in at least two separate pieces of work?** It goes in the "how you do something" skill for that task, or kelve suggests a new one. Until a task has come up twice, its lines go where a default would.
3. **Otherwise, it's a default.** It goes in the skill for the kind of work it was caught in: Rust, TypeScript, the words in an app, docs. If it was caught in more than one kind, it goes in Everywhere.

**Kinds of work are kelve's, not made up each time.** kelve has a fixed list, matched by the files a change touches, so a person has one Rust skill, not "rust", "Rust CLIs" and "rust-style".

**Before suggesting a new skill,** kelve compares its description with every skill you have. If one is close, it suggests adding to that one instead. That's how duplicates are stopped before they start.

#### How a skill grows

- **Adding is an edit, not a line on the end.** The `learn` job gets the whole skill and puts the new part where it belongs, next to the parts it's about.
- **If it says what a part already says,** the file doesn't change. The part gets one more piece of evidence in kelve's store.
- **If what you taught goes against a part,** it waits on the skills page, under that part: "You taught something that goes against this", with **Use what you taught** or **Keep this**. Home and the side list say so. Two parts that disagree are never both kept.
- **If it wouldn't fit under the 150-line limit,** it waits there too, until you've taken out a part.
- **Your own edits to the file win.** kelve rereads it, and never changes them back.
- **A changed part is checked again.** It replaces the old wording only if it does clearly better. A tie keeps what was there.

#### When kelve suggests a new skill

The `learn` job proposes, and kelve never makes a skill without you. It suggests one when:

- **a task has come up in at least two separate pieces of work,** with steps you approved or corrected, and no skill you have is close. For example, retrying network calls: a new "how you do something" skill;
- **a line only matters in one repository:** it moves to that project's skill;
- **a skill has reached its limit:** it's split by when it applies, as above.

A suggestion shows up on the skills page, at the top, under Suggested. You see why it's suggested and the draft in full, and three choices: **Create the skill**, **Add to** an existing skill **instead**, or **Not now**. To start one yourself, choose a new skill as you teach, in the debrief.

### 4. Each part is checked

A part of a skill earns its place by changing what your agent does. A **skill check** answers one question, on your own past work: **does this part change what your agent does?** "Better" is measured where it can be, by the verified score; a check only guards against harm (research/checks-design-round-two.md, from research/checks-review-code.md and research/checks-review-method.md).

1. **A signal in code.** When a part is checked, your agent proposes what kelve can look for in a change to tell whether it did what the part says: a line it adds (`WalkDir::new`), a line it mustn't add (`.unwrap()`), or a command it runs (`cargo clippy`), in the files the part is about. kelve tests it, never the agent. A part no signal can catch is judged blind (6).
2. **Tasks picked for the part.** Past tasks where the part is relevant: they touched the kind of files its skill is for, and best, what you kept touches what the signal looks for. The task the part was taught from screens only, never decides.
3. **Screening.** kelve reads the code at that task's start: does it already do it? Then one run without the part. Both, and it ends early: **Your agent already does this**.
4. **Paired runs, isolated.** On each relevant task, one run with the part and one without, a task at a time. kelve prepares each in its own folder, in the system's temporary folder, where no instruction file above it can reach it: a fresh copy of the commit the task started from, with no history and no finished code; a temporary home for the agent's settings, so no global skills, memory or hook reach it; and your skills installed there the way your agent reads them, the same in both runs but for the part (no other skill file in the copy carries the part). The request is what you first asked, without your corrections or commit bodies. kelve's jobs session starts each run headless, as its own agent (`claude -p`, `codex exec`, `gemini -p`, `qwen`, `copilot -p`, `droid exec`, `auggie --print`, `cursor-agent -p`), from a portable run spec (`kelve.run/1`, from `kelve check prepare`); it builds each run's change and runs the project's own tests in the run's copy, then `kelve check collect` hands them in. kelve reads each change and transcript itself. Cursor can't run without your account's own rules and plugins: its verdicts say so. Claude Code needs a sign-in it can carry into a temporary home: `claude setup-token`, once.
5. **Stopping, and the verdict.** As soon as it's clear, at six tasks at most: four tasks where only the run with the part did it, and none the other way round, and it **Changes what your agent does**. Then about 10 to 13 runs.
6. **The blind judge.** Without a signal, a fresh session of your agent reads the two changes as A and B, both ways round; kelve keeps which is which, and a preference counts only when both orders agree.
7. **Harm guards.** Whether each run's change builds and passes the project's tests, as the jobs session ran them in the run's copy, and the tokens each used.
8. **Using it isn't changing anything.** Whether the agent loaded the skill, from each run's transcript, is shown beside the verdict but never counts towards it: "loaded but not followed" points at the wording, "never loaded" at how it reached the agent.

| Verdict | Means | Colour |
|---|---|---|
| Changes what your agent does | Clear wins with it, no losses | holds |
| Your agent already does this | Without the part it does it anyway | a finding, with the one question |
| Not taken up | With the part, it still doesn't do it | not, with the one question |
| No clear change | Enough tasks, no consistent difference | a finding |
| Not enough yet | Too few relevant tasks so far: the part stays, and is tried again as work comes | waiting |
| Makes things worse | It breaks the build or the tests, or costs far more | not |

A part that changed nothing in two checks (already does, not taken up, no clear change) is no longer sent to your agent. It stays in the skill, marked not sent, for you to rewrite or delete; rewritten, it's sent and checked afresh. A part cut off mid-sentence can't be checked till it's finished. A check's runs are never your work: kelve keeps nothing of them from its hook, and never asks for them to be handed over.

Only what the agent says counts as under way. The `compare` job says, with kelve's `progress` tool, as each run starts and finishes; a check taken and not started in ten minutes, or with nothing said of it for an hour and a half, goes back to waiting for an agent, and says so.

Checks cost runs of your agent, so kelve batches them, says roughly what a check will use before it starts, and runs them only when you agree: at the end of the debrief that taught them, on home, or on the skills page. What checks find comes back to you where you are: on home, as the next thing to do when a part changed nothing, with the meter beside your agent moving; on the skills page, beside each part; and through kelve's hook, once, so your agent tells you in a line before its next piece of work.

### 5. Your agents get them

- **Through kelve's hook,** at the moment they help: your everywhere skill and the project's at the start and as you send a message; a kind's skill when the agent first reads or edits that kind of file.
- **Through MCP:** a new tool, `skills`, in case the hook didn't run.
- **Into each agent's skills folder,** with your yes, as `kelve setup` already asks for the hook. That way your skills work even where kelve isn't running, and in any agent that reads skills.

### 6. Proof: two scores

**One skill first.** People choose one kind of work to teach first: as they meet their agent, or from home once there's work behind it. It only decides what debriefs ask about first, and everything can still be taught, so a person's parts land close together and can be tested sooner. Proof is a path, three steps: **you teach it**; **it changes what it does**, by skill checks, at 3 parts that work, a first guess to set from real skills; and **it beats a standard agent**, a verified score, offered then and only for kinds with tasks (Rust, for now). Where there are no tasks, the checks are the proof. Your agent's page is offered at the last step, once there's a score to show on it. Then they pick what it gets better at next: what it knows stays, and proof counts from then. A debrief says what you taught that showed in this work, and what happened without it once a check has found that.

**Verified.** On kelve's hosted service, on shared tasks nobody sees in advance. This is the number you can show anyone.

1. You choose a kind of work, an agent and a model.
2. Your skills go to the service, with secrets and paths stripped first.
3. The service runs the standard agent and the agent with your skills, on the same model, on secret tasks of that kind. Hidden tests check each run, and a fixed judge scores the rest.
4. It publishes the result, dated: how often yours did better ("on any of these tasks, yours does better about 3 times in 4"), the gain in expert points with its interval, the tasks made better and worse, what the runs cost against the standard agent's, and whether the gain clears what a placebo skill gains on the bank. The squares are a picture, not the verdict: a test over every task is.

**A score is of your agent, not of a skill.** All your skills go, as your agent has them, and kelve's hook hands them over in the run as it does at home. The kind of work you choose only picks the tasks. So what you call your skills changes nothing: two people with differently named skills run the same tasks, scored the same way. It also tests what matters: whether your skills reach the agent and help, not whether one file reads well.

**What you're told about the tasks:** everything but the tasks themselves. For each kind of work:
- what the tasks are like, for example "Rust: command-line tools, libraries, and fixing bugs in code that already exists";
- how many there are, and how they're scored: the hidden tests, and what the judge looks for where tests can't tell;
- the standard agent's own result;
- two retired tasks in full, as examples.

The live tasks are never shown. They're swapped regularly, and the service turns away skills that name them. Skills raise the score only by making your agent better at that kind of work, so there's nothing to gain by aiming at the tasks.

**The terms your skills go under:** used only for that run, deleted after it, never read by a person, never used to train anything. The model provider's API is used on terms with no training and no keeping.

**Each score has its own link,** public only if you share it, and **your page** shows your character with the scores you shared beneath it, once you publish it. Neither ever shows your skills, your tasks or your work. There's no way to share or install someone else's skills, and there won't be: the point is that they're yours. How the page and the service work is in "The hosted service and pages", below.

### 7. Your agent, as a character

Your agent has a pixel character, shown in kelve and on your page. It's there to make your agent feel like your own, and to give people something to recognise. It's yours to design, and nothing about it is earned or tied to your skills.

**One framework for every character.** Every character is drawn on the same grid, 24 pixels wide and 27 tall, in layers, and moves the same way:

| Layer | Needed | How kelve moves it |
|---|---|---|
| `base` | Yes | Bobs while it waits |
| `eyes` and `shut` | Yes | Blinks |
| `light` | No | Glows, faster while it works |
| Arms, down and up | No | Waves and cheers |
| `legs` | No | Stays still while the rest bobs |

**Where it shows.** It shows where it's the subject or being celebrated, never to decorate a page: full size on Your agent, small on home with its name, status and how far it's come, and large and pleased on a verified score. Getting a score, choosing what it gets better at first, your skills and debriefs have none: those pages are about your work.

Its moves are waiting, working, pleased, hello and asleep. On home, where it's left on the page, it doesn't loop one: at rest it mostly stays still, with long, uneven pauses, and now and then blinks, looks about, shifts or waves; at work it works in stretches, with a breath between them. All of it stops for anyone whose computer asks for less motion.

**A robot to build, or anything else.** kelve ships a robot made from parts: head, antenna, hat, eyes, mouth, ears, body, chest, hands and legs, in four colours you choose. Your agent can also draw:
- **a part** for the robot (`kelve-part/1`): a few rows of letters, one letter for each colour, and where the part goes;
- **a whole character** (`kelve-character/1`): every layer, in the same way.

Colours can follow the ones you chose, so a part always matches. kelve checks each one before it shows: pixels only, within the grid, in a few colours, with no words or pictures from anywhere else. Before anything an agent made shows on your public page, kelve's service checks it again. The format is documented for agents to read, so "make me a cat character" just works.

**Its name** is "Sam's agent" until you give it one, if you do. Nothing else about the agent is shown: not which agent it is, not how long it's been learning.

## Rules that change

kelve's rules (`AGENTS.md`) change in four places. They need deciding and writing before any of this is built.

- **What leaves.** Today: knowledge goes out, work never does. New: nothing of yours leaves, except your skills, to kelve's hosted service, for a verified run you asked for, under its terms. Secrets and paths are stripped first. Your work, messages, edits and tasks never leave.
- **Models and keys.** Today: kelve has no model and no key of its own. New: the app still has none, and every job is your agent's. The hosted service runs agents on its own keys, for benchmarks only.
- **The shared graph.** Goes. Nothing goes to it, and nothing comes from it.
- **Signing in.** Stays, for one thing only: your account on the hosted service, for verified runs and your page.

## What we keep from kelve today, and what we don't

| Part of kelve today | In this version | Why |
|---|---|---|
| The local service, settings, updates, problem reports | **Keep** | The base everything runs on |
| Pairing your browser with kelve | **Keep** | Stops other websites and programs reading through kelve's local address |
| The job queue and the agent's list | **Keep** | Every new job runs on it |
| `crates/graph-api`, the client and stand-in for the hosted service | **Keep, changed** | Gains the benchmark's and the page's API; the graph's goes |
| `kelve mcp`, `kelve setup`, the installer | **Keep, changed** | New tools: `skills`; `hand_over`, for handing work over; `open`, for kelve itself, what "Open kelve" means; `set_aside`, for a job an agent can't do properly; and `progress`, for a check's runs. Setup also offers to put your skills in each agent's skills folder, asks nothing about marks, and ends by opening kelve, at home, where you pick what your agent gets better at first. |
| The hook (`kelve moment`) | **Keep, changed** | Catches corrections as you send messages, delivers skills, and knows which worktree is a test run |
| Showing work as it's finished (handoff) | **Keep, changed** | Opens the debrief, and now records what was handed over, to compare with what you commit |
| Notes: with the work, just for you, and for the agent | **Drop** | They don't fit the app. To change the work, you tell your agent |
| Reading changes from git, reading files with secrets masked, fencing | **Keep** | The material for every job |
| `marks.md` | **Keep, changed** | Kept by kelve, never asked for: a plain list of the ideas you know, which "I know this" adds to. It says which ideas are new to you, when research explains them. Levels, areas and the rest of v1's shape are gone; of an older file, only `never` is read |
| `kelve marks`, the `marks` and `set_marks` tools, the What kelve marks page | **Drop** | Nothing asks how much to mark any more. Settings still lists the ideas you know, to take one back |
| The store, SQLite | **Keep, changed** | New tables for candidates, lines, tests and scores |
| Reading jobs, the way in, reading plainly | **Drop** | The debrief needs none of it |
| Signing in to the hosted service, with GitHub or Google | **Keep, changed** | Now for your account, verified runs and your page |
| Entries, relations, the shared graph, contributor terms | **Drop** | The shared graph goes |
| Lessons | **Drop** | Skills do this job better, and stay private |
| In the web app: the change page, file view, the agent's list, settings | **Keep, changed** | The change page becomes the debrief |
| In the web app: the folder page, margins, entries, Knowledge, search, Adding | **Drop** | All serve reading files and entries |
| New in the web app | **Add** | Skills, your verified scores, and your agent's character |

Build alongside today's kelve, switch the change page over once the debrief works, and remove what's marked **Drop** in one clear-out once the next experiment says build it.

## The jobs

Five, all new, all on kelve's existing queue. Each answers in markdown where a person reads the answer, so kelve can render it the same way everywhere. Your agent takes them, and kelve checks each answer's shape before it takes it.

- **`debrief`**, one per piece of work worth one. Material: what of the change no other debrief covered, fenced, secrets stripped; your skills that applied; the project's instruction files. Answers with one markdown file in the format above: what it did, in at most three sentences with links to the code; how it went about it (each choice, why, what else it could have done, its lines, the skill it would go in, the one question only you can answer, and its ways into a rule); which skills applied, whether each held and what shows it; and the ideas the work rests on.
- **`learn`**, when there's something to learn from. Material: a correction and what the agent had just done, your edits to what it handed over, or what you taught in a debrief; and the whole skill each belongs in, so an addition is an edit in its place. Answers with additions to existing skills, each a part under its `###` heading with its evidence, phrased as a default, a step or a mistake to watch out for, never a fix to particular lines. For what you taught, only a heading and a place: your words go in as you wrote them. And, when it's worth it, a new skill to suggest, drafted in full.
- **`research`**, queued by you from a choice in a debrief. Answers with a short answer, the ways it compared, the one it suggests, and where it looked.
- **`explain`**, queued by you from an idea in a debrief. Material: the idea's name, the change's lines that use it, and what `marks.md` says you know. Answers with a short explanation in markdown, using the change as its example.
- **`compare`**, for skill checks. Your agent starts each of a check's runs headless, as its own agent, in the folders kelve prepared, says as each starts and finishes, and hands in how the build and tests went. With it, **`signal`**, what kelve looks for in code, and **`judge`**, a blind judge's fresh session.

## The hosted service and pages

kelve's hosted service already runs the shared graph, at `graph.kelve.ai`, from a private repo. The benchmark and the pages are built into that same service, on the same infrastructure, so most of what they need is already there. Its code, and how it's hosted, stay private; this repo gets its API's shapes, the one client for it, and a stand-in for tests, as it did for the graph (`crates/graph-api`, `docs/hosted-api.json`).

### What it already has, and keeps

- **Accounts, and signing in** with GitHub or Google, from a person's kelve, with one key per computer. Your page belongs to that account.
- **Deleting an account,** which now takes the page, the character and every score with it.
- **Calling models** from any provider, priced call by call, with spending limits. The judge and the runs use it.
- **Measuring its judges** against cases with known answers, mixed in with real work, so a judge that drifts stops counting.
- **Background work** that any number of workers share, retried when it fails.
- **Rate limits, the operator's brake, and anonymous counts**, as the graph has them now.
- **Its environments:** development, staging and production, each with its own database.

### What's new in it

**The task bank.** For each kind of work, realistic, self-contained tasks: a starting folder, the request, hidden tests where the work can be tested, and what the judge looks for where it can't. Never published. Tasks are swapped out regularly, and each score names the version of the bank it ran on.

**Standard runs, kept.** The standard agent is the same for everyone, so its runs are done once for each task, agent and model, several times over, and kept. A person's verified run then only needs the agent with their skills, which halves its cost. When a new model or agent version comes out, the standard runs are done again on it.

**A run, step by step:**

1. kelve sends all your skills, with secrets and paths stripped, with the kind of work, agent and model you chose. The service checks them as it does an entry today, and turns away skills that name tasks from the bank.
2. Each task runs in its own sealed container: the agent, run without anyone at the keyboard, with your skills in its skills folder and kelve's hook handing them over as at home, the task's starting folder, and a limit on time and spend. It can reach the model provider and nothing else.
3. When the agent's done, the hidden tests are put in for the first time, in a fresh container, and run. The judge scores what the tests can't.
4. Each task runs more than once, to smooth out chance. The gain is how many tasks your agent did better than the standard one, and the hidden tests each passed.
5. Your skills are deleted as the run ends. They're never logged, never kept, and never read by a person.

**What it costs, and who pays,** is still open (below). The service says what a run will use before it starts, and an account has a limit a day.

### The pages

**Your page,** at `kelve.ai/@yourname`, shows:

- your character, animated, and its name;
- for each kind of work, one square for each task, coloured for better, the same or worse than a standard agent, and the result as "10 of 12";
- under each, the model it ran on and the month, and nothing else about the agent.

It shows the scores you shared, while you have it published. Choosing its address comes first, and is only for the page: sharing a score never needs one.

**Each score has its own page,** at `kelve.ai/s/<id>`, for sending to someone: the score, the kind of work, what ran (agent and model, such as "Claude Code on Sonnet 5.5"), the bank's version, with a link to the bank's page, and the date. Anyone can open it and see kelve ran it. While your page is published, it shows your agent's character and name too, with a link to your page; otherwise it shows nothing of you.

**A badge for a README,** at `kelve.ai/s/<id>.svg`, keeps the same rule.

**Each bank has a page,** at `kelve.ai/b/<kind>`, and a manifest: what the bank holds, in counts, and a hash of every live task, revealed as it retires.

**Links preview well.** While your page is published, a shared score's link and your page's show a card: your character, its name, and the headline gain, made by the service as an image. Otherwise a link shows plain text, its title and a line saying what the score is.

**You decide what's public.** Nothing is public until you share it. A score is public only once you share it, from the score in kelve: Share this score, or Keep it private. You can take it down from the same place, and its link finds nothing again. Your page is public only once you publish it, and you can take it down at any time; your shared scores stay at their own links.

The pages serve their own fonts, the files kelve.ai serves, and load nothing from anywhere else.

**Your name** on the page is checked for length, anything offensive, and a secret or path pasted by mistake, before it's shown.

### What the service stops doing

Everything that serves the shared graph: ideas, entries, relations, lessons, the reading tokens and the contributor terms. It's retired in its own clear-out, after the app's, once the app no longer asks for any of it.

## In, and out for now

In: any text kelve reads (code, Markdown, config, CSV), and any agent kelve's hook supports.

Out, for now:

- Teams, and companies setting their own tasks.
- Files kelve can't read as text: Word, Excel, design files.
- Sharing, publishing or installing skills between people. Never.

## The experiments

### Done: is a briefed agent better than a standard one?

Six tasks in different kinds of work (a Rust command-line tool, a TypeScript config loader, a README, the words for a "Delete project" screen, a Rust parsing library, a React component), written by an agent that never saw the person's taste. Each was done five times on the same model: twice standard, twice with the person's brief, and once with a popular generic skill. A judge per task, blind to which run was which, debriefed every decision against the person's full taste, scored quality and ranked the runs.

| | Standard | Briefed | Generic skill |
|---|---|---|---|
| Decisions the person would change, per run | 7.7 | 4.3 | 7.5 |
| Brief's preferences followed | 67% | 92% | 65% |
| Unwritten preferences followed | 70% | 77% | 68% |
| Mean rank, of 5 | 3.9 | 1.6 | 4.0 |

Briefed beat standard in 23 of 24 head-to-heads, and the generic skill in 12 of 12.

What to be careful of: every run could see kelve's own `AGENTS.md`, which repeats five of the brief's preferences, so the standard runs were partly briefed and the real gap is likely larger. Six tasks, one judge each, and the judges were models. The React component wasn't compiled.

### Next: does kelve's loop make better skills, and do they raise the verified score?

Two questions, run together, outside kelve's own repo so its `AGENTS.md` can't leak in.

1. **Does catching beat writing a skill in one go?** A simulated person with real expertise a model lacks: a house API with its gotchas, a release process, conventions. They do several tasks with an agent, correcting it along the way and editing what it hands over. Then a skill is made three ways: written in one go from a description; made by kelve's loop, from the corrections and edits, tested and pruned; and none. All three are compared on new tasks.
2. **Do skills raise the score others can check?** The new tasks include shared ones with hidden tests, not only fit to the person.

Decided before running:

- **kelve's loop works** if its skill has at least 30% fewer decisions to change than the one written in one go, and passes at least as many hidden tests.
- **The verified score is worth building** if skills raise hidden-test passes by enough to show on a page: at least 2 more tasks in 12.
- If skills help fit but not hidden tests, Fits you is the product and the verified score needs tasks that reward expertise, not general skill.

## Building it

Small pull requests, each one usable. In this repo:

1. **Skill files:** scopes, reading and writing, and the `skills` MCP tool.
2. **Delivery:** the hook adding skills on the agent's events, and setup offering each agent's skills folder.
3. **Catching:** corrections from the hook, what was handed over against what's committed, and the `learn` job.
4. **The debrief:** the job, and the page in place of the change page.
5. **`research`,** queued from the debrief, answered in place.
6. **Skill checks** with `compare`, on past work, and their five states.
7. **Fits you,** blind, kept over time.
8. **The character in kelve:** the pixel framework, the robot's parts, how it moves, and parts and characters made by your agent.
9. **The hosted service's new API** in `crates/graph-api`, with its stand-in, and sending a verified run from kelve.
10. **Sharing a score** from kelve, and taking it down; **publishing your page**, and taking it down.
11. **The clear-out:** everything marked **Drop**.

In the hosted service's own repo, alongside:

1. **The task bank** for one kind of work first, with its hidden tests and the judge's cases with known answers.
2. **The runner:** sealed containers, the agent run unattended, hidden tests after, the judge.
3. **Standard runs,** kept for each task, agent and model.
4. **Verified runs** for an account, with limits and costs.
5. **The pages:** your page, a score's own link and its badge, each bank's, and the link preview with your character.
6. **Retiring the graph's work,** once the app no longer uses it.

## Open questions, not needed to start

- Who pays for verified runs, and how many are free.
- Which agents and models can be scored. Both runs must use the same, or the gain means nothing.
- The exact terms, word for word, before anyone sends a skill.
- Which kinds of work are on kelve's list first, and how a change that touches several kinds is matched.
- How close a draft's description must be to an existing skill's before kelve suggests adding to it instead.
- Where the line for a debrief sits. About 20 lines of code is a first guess, to tune on real work.
- Skills that add capability fade as models improve; skills that hold preference last. How the page shows that fairly.
- A score proves a setup, not a person. How much of the record behind it (debriefs, how long) the page needs to make that clear.
- What happens when a skill disagrees with a project's own `AGENTS.md`.
- Whether people can share a character they or their agent made, when skills themselves are never shared.
- Whether people will want more than one character, such as one for each kind of work, and how scores split between them.
- Which kind of work the task bank starts with. One kind done credibly beats several done thinly.
- Which agents the runner supports first. Each needs to run unattended, in a container, with a skills folder.
- How many times each task runs, for a gain that's steady from one run to the next without costing too much.
- What the hosted service is called, now it's no longer a graph, and whether it moves from `graph.kelve.ai`.
