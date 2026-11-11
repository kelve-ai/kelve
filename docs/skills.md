# Skills from your work, and proof they make your agent better

> kelve no longer works this way. It is now the persona loop alone ([persona.md](persona.md)): no debriefs, skills, checks of skills, jobs session, your agent or hosted account. This page is the design kelve had before, kept for the record until its code is taken out.

Status: proposal, 4 November 2026. Much of it is now built. It replaces the earlier proposal for debriefs and briefs.

## The idea, in short

Everyone gets the same agent. What one person knows that it doesn't is what makes theirs better than anyone else's. A standard agent is that same agent, as it comes from its provider, with nothing the person has taught it. kelve turns that into skills your agents use, and proves they work.

1. **You work with your agent as usual.**
2. **kelve catches what you know that your agent didn't:** what you correct while it works, what you change after it hands over, and the calls it made that nothing told it how to make.
3. **A debrief** says what your agent did, in a few sentences that lead to the code, then goes through how it went about it: what you corrected, and each choice it made, one at a time, with its question for you. What you teach goes into your skills, in your own words, and nothing else does.
4. **Your skills are updated.** They're standard skill files, private to you, and every agent you use gets them.
5. **Each part is checked.** A part that changes nothing twice is no longer sent, and one your agent still gets wrong gets one question for you: nothing rewrites a part but you.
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

**One question at the hand-over** (round two: boards LoopHandOver, LoopGoDeeper and PartHintsAsk; `core::questions`, `server::teach`, `server::under_part`, `server::results`). Your agent writes a debrief as it hands each piece of work over, as below, and kelve asks you one question from it, the one that matters most, on a page of its own (`#/q/<debrief>`), and nothing else:

- **What the question is about.** Where you corrected your agent while it worked, the question is about that, and its draft starts from your own words. With no correction, it's about the agent's most consequential choice, drafted from the reason it gave.
- **The draft is the shape of a part that changes what an agent does.** Most people take it, so it says the specific thing to do, naming the language's, its libraries' or its tools' own thing where there is one (a crate, a command, a type, a flag, a value such as an exit code); when that applies, with its exception, in the same sentence; and why, in a clause. A correction reads "Don't X; do Y, because Z", from your words. The why is only ever yours, or the reason your agent really had: when there's neither, it's left out, never made up. Naming the specific thing, and a rule that says its own exception, are what's been measured to change what an agent does; vague rules, and ones that say what it already does, change nothing. Trivial work, a rename or a typo, gets no question, and kelve says nothing.
- **The page.** What the agent did, in its own words and ink, its phrases leading to its lines, which open beside it; the question, in italics, kelve's and never saved; and the agent's draft of your answer, faint under the caret. **Tab** takes the draft, typing writes your own, and **↵** ends it. **Skip**, beside those keys, lets the question go, by a click or its own key, **S**: with Option on a Mac, or Alt elsewhere, while you're writing, where a letter alone is a letter. The header steps aside, with one quiet way back: **Home**, Esc. Esc closes the code first when it's open beside the question, and otherwise goes home; it never lets a question go, so the question is there when you come back.
- **The answer becomes a part** of the right skill at once: the agent's heading, in its ink, over your answer as you wrote it or took it. Its check starts by itself, kelve running it once the jobs session says what to look for, and the page says how it's going ("Checking it now: 1 of 4 past tasks redone").
- **One question under a part.** When kelve's own checks find the answer left hanging ("…because"), too short to act on, or, in a skill for a kind of code, naming nothing for your agent to use or do (no code, and no library, command, type, flag or value), it asks one question under the part, in that order: for the last, "What exactly should your agent use, or do? A part that names it usually changes what your agent does." How you work and skills for words are never asked that. It's a nudge, never a gate: Skip it, and the part stands as you wrote it and is checked as before. kelve tells a name from a word by how it's written: in code, with a capital mid-sentence, in capitals, or said to be a crate or a command ("the clap derive"); a name written as a plain word ("use thiserror") reads as a word, so put it in a code span. Your answer under a part is held to the skill's 150 lines, like any addition. and your agent drafts the answer, a small `question` job; the answer is the part's next paragraph, and the check starts once it's settled. On the skills page, a part a check found changed nothing, or that wasn't followed, has one question under it too: for a part about code with no example, "What does it look like in code?"; else the agent's, from what the check found. Nothing rewrites the part, and there's one question a part.
- **One more?** **↵** brings the next question most worth teaching, from any pile, never a list. Stopping, by going home with Esc or by leaving, leaves nothing counted.
- **Going deeper** in a skill (home's **Teach Rust ↵**, or the skills page) is the same page, its pile a question at a time.
- **Which question next** is in plain code (`core::questions`): questions for a skill that can be checked and scored before How you work's, whatever they're from; then what you corrected first, in your own words; then choices that recur across tasks or touch the most code; then areas with a verified benchmark; then the newer. So home's top line, and One more, come to How you work only when no other skill has a question waiting. A question drops out when the code it's about has changed or gone, when a part already covers it, once it's been let go twice, or after two weeks unseen; near-duplicates in different pieces of work are one.
- **What came of checks** is told at your next hand-over, in your agent's own words, in a line ("Your “Walk folders with walkdir” part: changes what your agent does. Your agent did it with the part and not without it, on 4 of 4 past tasks."), and home has it as its top line.
- **Each skill is a pile**: the questions in the debriefs your agent wrote, and what you corrected while it worked or changed after it handed over, which the `learn` job keeps with the question it answers, your own words as its draft. Nothing in a pile is a to-do: it's never counted, and what isn't asked fades.
- **Someone new** has nothing to set up first (board LoopFirstRun, `server::first_run`). Installed, kelve opens on its first question, on their latest commit in a language with a verified benchmark (Rust, Python and TypeScript for now: `core::first_skill::VERIFIED`, the one list). Its skill is that language: "It goes into Rust, your agent's first skill." When the latest commit isn't in one, the question is on the latest work that is, across their recent repositories, and the line above it says which. When none of it is, kelve says so plainly ("Hand over some Rust, Python or TypeScript") and starts nothing it can't score. Answered, the page asks them to start their agent on kelve's jobs, with the command and Copy, and ticks over as soon as kelve sees the session. The afternoon the part holds, home's top line says so, with **Meet your agent ↵**: the look and the name come then, not before.
- **Home** (board LoopHome, `server::home`) only tells and opens: nothing is edited or done there. Under the agent's name, one line from its jobs session (board JobsSessionLine): what it's doing, or, while kelve runs a check itself, that kelve is checking, with its runs done, "Ready for the next job", or, with jobs waiting and none doing them, what waits and the command that starts one, with Copy. Then the skills closest to a verified score, or worked on last, up to three, each as a track ("Rust: 1 part holds. 2 more for a verified score."), and the rest on one quiet line that opens Your agent ("Also SQL, Python"). A track opens its skill's questions when it has some waiting, by a click or its key, `1`, `2` or `3`, said quietly beside it; with nothing to ask, it opens the skill. Then the top line, a heading and a sentence ending in what ↵ opens: a part that changes what your agent does opens the part; one that changed nothing, the part and its question; three that hold, the score in Your agent; a score, Your agent; "Teach Rust", its questions, best first.
- **The timeline** keeps its lines and pixel icons: work handed over, each part added, each check with a square for each past task redone, and verified scores, results and scores in the check's purple. Each line opens where it happened. There are no debriefs of a piece of work on home, and work with nothing to teach adds nothing to it.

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

One viewer shows the code, on the debrief's facing pane, at three distances: **These lines** (`1`), for what you're on; **Whole file** (`2`), with what's as before folded and each choice where it is; and **All files** (`3`), in their folders. **Full width** (`f`) shows the files beside it, in a list whose edge drags wider or narrower, or moves with the arrow keys, and stays where you leave it; folders that hold only one folder share its row (`crates/server/src`), and a name too long for its row loses its middle, never its end, and says its whole path on hover. Beside a question the code sits at the top of the page from the start. It has no Previous and Next in a debrief, because the document goes on by itself. Drag its edge to change its width, or use `-` and `=`. Phrases in the prose lead to their lines. One link is live at a time, the one you're on, or one you've rested on for a moment, with one thread to its lines, which come level with it. A jump to code far away is a short fade, not a scroll. Every button on the code has a key, shown on it.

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
- **One piece of work, one debrief.** Work on one branch of a repository, from any session and any of its worktrees, within a working day, goes into the debrief you haven't sent yet. When what's new has something to teach, your agent brings that debrief up to date; when it doesn't, the debrief covers it without being written again. More on the same work is the branch handed over again, as a worktree is, or one commit, or what isn't committed, that changes a file the work changed. One commit that changes only other files is a piece of work of its own: it gets its own debrief when it has something to teach, and none when it hasn't, so a small fix never asks the earlier work's question again. Worktrees on different branches stay apart until they're merged, and then the merge adds nothing.
- **Once you send it, it's closed.** Work handed over after that goes after it, as "Since you read it", only when what's new has a choice worth teaching; otherwise nothing new appears.
- **You choose how often,** in settings: **For work worth one** (the default), **For every handover**, or **Only when I ask**. To ask, use **Debrief it** on home, or tell your agent "debrief this".

#### How your agent works with kelve

kelve never starts your agent. It works through what your agent already has: kelve's hook, its MCP tools, and your skills.

**On its own, your agent:**
1. gets your skills as it works, through the hook;
2. hands over finished work, once;
3. writes the debrief, when one is due.

**From kelve, you can ask it for more.** Each becomes a job that waits for your agent:

| In kelve | What your agent does |
|---|---|
| A line starting with `?`, in an answer | Researches the question, and answers under it |
| **Explain it in this code**, under an idea you asked about, or a term in the prose elsewhere | Writes a short explanation of an idea |
| **Send**, with what you taught | Gives your words a heading and a place in your skills |
| **Check it**, on a skill | Redoes past tasks with and without the part, only once you've started it, because it costs runs |
| One line, where you change your agent's look | Draws a part or a character three ways, for you to choose from |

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
- draft: Write a retry as a loop by hand while it's a fixed number of tries, and use the `backoff` crate once it needs jitter or a cap on the total wait, because by then the loop is longer than the call.
- heading: Retry by hand until it needs jitter
- section: How you like it

**I wrote the waiting by hand**, [20 lines](src/retry.rs:12-30), rather than add
`backoff`. Next time I'd as likely add the crate. It uses [[exponential backoff]].

### Retry only timeouts and server errors, not 4xx
- lines: src/fetch.rs 59-66
- rests on: HTTP status codes, Idempotence
- skill: rust
- ask: Which failures are worth trying again?
- draft: Don't retry a 4xx, except a 429 after the wait its `Retry-After` gives; retry timeouts and 5xx, because only those can pass next time.
- heading: Don't retry a 4xx; retry timeouts and 5xx
- section: Watch out for

**Timeouts and server errors often clear up by themselves.** A 4xx
[means the request itself is wrong](src/fetch.rs:59-66), but a 429 means the server is busy.

The question and the heading are about a habit that holds in any project in that kind of work: kelve sends back a choice whose `ask` or `heading` names a type, function or constant the change defines, one of its files, a number its code writes, or the project's own name (`core::own`), with what to fix. The language's, its libraries' and its tools' own names and values are wanted, there and in the draft: a crate, `Cargo.toml`, `--locked`, exit 64, HTTP 429, SHA-256. The heading is the rule, in at most 90 characters, the one limit for a heading wherever one is written or checked; it may say what not to do ("Don't unwrap in library code"), but never answer the agent ("No, use walkdir", "Don't do that"). What was done here goes in the why. A choice that would start a skill the person hasn't got gives `about:`, what it's for, starting "Use when".

## What it used from your skills

- rust: Errors are one enum, with a message for each: followed: [`RetryError`](src/retry.rs:4-9) has a message for each.

## What it rests on

- **Exponential backoff:** waiting longer after each failed try.
````

- **What it did** is at most three sentences on what's different now, for someone who uses it. Nobody is asked to judge it: it's there to say what happened, and to lead to the code.
- **Each question is a `###` heading under `## How it went about it`,** saying what it chose, as a sentence, followed by a short list of fields, then why, in prose, which kelve shows above the question. The first is the one kelve asks at the hand-over: about what you corrected while it worked (`from: what you said`), else the choice that mattered most; the rest go into their skills' piles, for later questions. Usually one to three, and none for small work.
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
  - every choice has an `ask` and a `draft` of the person's likely answer, at most 50 words: from their own words when they corrected the agent, else from the reason it gave, in the shape above;
  - every choice's `heading` is at most 90 characters;
  - every phrase's link is to a file the change touched;
  - the markdown uses only headings, paragraphs, lists, tables, code, bold, italics, code spans, links to sources, and the phrase links and `[[names]]` above.

  A debrief that fails a check goes back to your agent once, with what to fix. If it fails again, home says so, with **Ask it again**.
- **`## How it works` and `## Decisions` are no longer asked for.** Ones kept from before still read, with their decisions shown as choices.

**While it's written**, the debrief shows what your agent is doing: reading the files, writing it up. If your agent is busy with something else, it says the debrief waits until your agent is free, and that it'll be on home when it's ready. **Once you send it**, its end shows what you taught as the parts of skills it became, with the skill beside it, the new parts marked. Then it offers to find out if they change what your agent does, there and then: **Check them** (⌘↵, or Ctrl+↵), or **Later** (`l`), with the past tasks and runs it takes. Each part says how its check is going as your agent does it, and the end says what it found, and leads to the skill, to rewrite a part in. Before your agent has put what you taught in a skill, the end says it will next time it works. With checks set to run by themselves, it just says your agent will check them when it's next free.

#### Research

A line starting with `?`, in an answer on the question page (at the hand-over, going deeper, or under a part, on the skills page too), is a question for your agent. ↵ on it asks.

1. kelve queues a `research` job for the jobs session, holding the question, what it's about (the choice, with kelve's question, the ways you're weighing and why, or the part), its lines of code, and what you've written so far.
2. Under your line, faintly, the page says **Your agent is looking into it.** while a jobs session is doing kelve's jobs, or **Waiting for your agent to look into it.** while none is, in the same colours as a draft being written.
3. Your agent answers in a fixed shape: a short answer, the ways it compared (a list, never a table, each with one thing for it and one against), the one it suggests, and where it looked.
4. The answer lands in place, faint, under your line. Tab takes it, as with a draft; typing over it writes your own; Esc lets it go. What you take is your text, to keep or change.
5. `?` lines never go into the skill: ↵ on any other line ends the answer, without them.

What's asked, and what it's about, is kept in kelve's store, with the question it was asked on.

It answers in markdown too, in a fixed shape:

````markdown
#### What your agent found

Retry **429** too. It means the server is busy, not that the request
is wrong, and it usually says when to come back.

- Leave 429 alone: nothing to change, but a busy server stops the download.
- **Retry 429, as Retry-After says**: does what the server asked, for a few more lines.

**It suggests** retrying 429, waiting at least as long as `Retry-After`.

Sources: [RFC 6585](https://www.rfc-editor.org/rfc/rfc6585), [RFC 9110](https://www.rfc-editor.org/rfc/rfc9110)
````

kelve leaves out its heading, and shows the rest as it'll read.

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
| **How you like it** | Your defaults for a kind of work: Rust, the words in an app, docs; and one for how you work, whatever the work is | kelve's hook hands it over whenever your agent touches that kind of work, so it never depends on the agent remembering to load it |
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

**The skills page** lists skills by name, in one list: a skill can be called anything, and the agent finds it by what it says it's for. One way to edit: the skill is always editable in place, as live markdown, its title and what it's for included, and saved as you type; what's wrong is said in a sentence, and nothing's saved till it's right. Beside each part's `###` line, in the margin, is its state and what its check found; what needs you, such as something you taught that goes against a part, is above it. A part that does nothing, you delete, as you'd delete any line. One **Check**, for the skill's new parts.

#### What makes a part worth keeping

A part earns its place only if it tells your agent something it wouldn't do on its own:
- a default that isn't the model's;
- a step it skips;
- a mistake it makes.

Everything else is dead weight. It costs reading, and it crowds out the parts that matter.

- **It comes from you.** Skills an agent writes for itself, from what it already believes, make it worse. Every part is what you taught, in your own words: the `learn` job gives it only a heading and a place. From a correction or an edit, it phrases a draft for you to teach as it stands or leave. It never adds what it thinks is good practice.
- **It's general, not a copy of one piece of work.** No paths, names or values from the work it came from. Templates with fixed paths override the task in front of the agent and make it worse. An example from your code is fine, shown as an example.
- **It has three pieces:**
  - a `###` heading that is the rule itself, in at most 90 characters, saying what to do or what not to do;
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
3. **Otherwise, it's a default.** It goes in the skill for the kind of work it was caught in: Rust, TypeScript, the words in an app, docs. If it was caught in more than one kind, it goes in How you work.

**How you work is the last resort, and second to the rest.** It's for how you want an agent to work, whatever the work is: when to stop and ask, how much to change at once, what to say as it hands over. A skill should be specific, and testable, so whatever can be said as a practice in a kind of work goes in that kind's skill, and the agent's instructions say so. How you work differs from every other skill in five ways:

- **Only what you corrected goes in it.** A debrief may name it only on a question about what you said or changed (`from: what you said`, `from: your edit`); kelve sends back one that puts the agent's own choice there (`core::debrief`).
- **It's never checked.** Its parts have no check, no state and no verdict, are never held back, and are always sent to your agent. Its page says so, in a line, and has no Check.
- **It has no track,** and counts towards no verified score.
- **Its questions come last:** after every other skill's, on home's top line and in One more. They're still reached from its page's Teach.
- **On disk it's `everywhere`,** the name every agent's skills folder has it by, with the description that makes agents load it always ("Use always, in any project."). kelve shows it as How you work. A kelve from before, where it was titled Everywhere and checked, puts its title right as it starts, where the title is still kelve's own, and forgets what checks found of its parts (`server::how_you_work`).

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
2. **Tasks picked for the part.** Past tasks where the part is relevant: they touched the kind of files its skill is for, and best, what you kept touches what the signal looks for. Past tasks are the work handed over in kelve, and the recent commits in the repositories kelve knows, so a first part can be checked on the first day: each commit from its parent to it, asking what its subject asks without how it was done (`core::skills::tasks::from_commit`), kept as the commit; merges, releases, bumps and changes to skills alone aren't tasks. The task the part was taught from screens only, never decides, whether it was handed over or is the same commit in the history.
3. **Screening.** kelve reads the code at that task's start: does it already do it? Then one run without the part. Both, and it ends early: **Your agent already does this**.
4. **Paired runs, on your own agent.** On each relevant task, one run with the part and one without, a task at a time. Both are your agent as you have it set up: your home, your sign-in, your settings, your other skills and instruction files, the same in both runs. What makes them a pair is the part alone. For as long as a part is being checked, new or checked again, it's held back from everything kelve sends your agent: the hook, the `skills` tool, and the copies agents read in their skills folders (`.sent`), so your skills don't carry it in either run, in any agent. When the check ends it's put back, as its verdict says; stopped, it's put back at once; and a check no agent has taken up for an hour and a half, as one whose jobs lapsed, or across a restart, puts it back until one does (`skill_checks::held`). Only the run with the part gets it, the way your own sessions get your skills where kelve can: from kelve's hook, with the same lead and fence, on the same moments (your message for How you work and a project's skill, the first file of its kind for a kind's skill), the part alone under its skill's title and section. That's so where the agent runs its hook where it can read the run's folder (Claude Code and Codex, which run hooks outside their sandboxes; Gemini CLI and Qwen Code on macOS, whose Seatbelt sandbox lets them), you have kelve's hook in that agent, and the hook gives that skill in your own sessions; a skill for how you do something, which your sessions load themselves, never is. kelve writes what the hook gives beside each run (`kelve-hook.json`), the run without the part saying nothing, and `kelve moment` reads it there, never reaching kelve, so a run's sandbox stays as it is; it keeps what it gave in the run's own temporary folder, and the verdict says whether the hook gave it the part, never that it loaded. The route is fixed by a check's first run, so one check never mixes them, even across an update. Elsewhere, the run with the part gets it in its own copy of the project: as a skill of its own in your agent's project skills folder (`.claude/skills`, `.agents/skills`, `.gemini/skills`, `.qwen/skills`, `.github/skills`, `.factory/skills`, `.augment/skills`, `.cursor/skills`), named for the skill and the part, with the skill's description, since an agent may read your own skill of the same name first; for an agent with none, as a section of the copy's `AGENTS.md`, which every agent reads. The run without it gets the same copy without it. kelve prepares each copy in its own folder, in the system's temporary folder, where no instruction file above it can reach it: the commit the task started from, with no history and no finished code, and no other skill file in it carrying the part. The request is what you first asked, without your corrections or commit bodies, and never with the part's own answer: a sentence that names what its code or its signal names is cut back to what was asked, or left out (`without_the_answer`). Each run is made afresh each time kelve starts it, so a run started again never starts in a copy an earlier one changed. kelve starts each run itself, headless, as its own agent (`claude -p`, `codex exec`, `gemini -p`, `qwen`, `copilot -p`, `droid exec`, `auggie --print`, `cursor-agent -p`), inside that agent's own sandbox, from the script it wrote for the run (below, **kelve starts your agent for checks**), with a portable run spec beside it (`kelve.run/1`) that says plainly how the run was set up and confined. Each run is told the model you chose to check with, the same for both runs of a pair and for its judge, always (below, **The model checks use**). The run's last step builds its change and runs the project's own tests, inside the same sandbox. kelve reads each change, how its build and tests went, and its transcript itself. kelve's hook keeps nothing of a run, a run can't hand work over, and it takes none of kelve's jobs; in a run it gives only the part, where the check gives it that way. kelve never reads a keychain or copies a sign-in. Only when your own set-up would carry the part in both runs, as a copy of it in your agent's skills folder that isn't kelve's link, does a check fall back to a temporary home for the agent's settings, with your skills as they're sent installed there, the same in both runs, and the verdict says so. There, a run signs in with what its agent takes from your own environment, as your shell profile sets it; for Claude Code, if it can't, home's jobs line asks, once, for a token from `claude setup-token`, kept sealed like a key, used only for checks that run apart, and forgotten in Settings, under Skill checks; any other agent's check stops, saying what to set in your shell profile. On your own agent, a check whose agent isn't signed in waits (below, **Whether your agent is signed in**). No API key is ever asked of anyone with a subscription.
5. **Stopping, and the verdict.** As soon as it's clear, at six tasks at most: four tasks where only the run with the part did it, and none the other way round, or five and at most one the other way round, and it **Changes what your agent does**. Then about 10 to 13 runs.
6. **The blind judge.** Without a signal, a fresh session of your agent, which kelve starts in an empty folder and which only reads, reads the two changes as A and B, both ways round at once; kelve keeps which is which, and a preference counts only when both orders agree.
7. **Harm guards.** Whether each run's change builds and passes the project's tests, and the tokens each used. Each run is asked, as its last step, the same in both runs, to run a script kelve writes in its copy (`.kelve-guards.sh`): it builds the change and runs the tests as the project does (`cargo test --no-run` then `cargo test`, the `package.json` test script, `pytest`), inside the run's own sandbox, and writes how each went. kelve's script runs them, not the run's own commands, so a signal that looks for `cargo test` in what a run ran isn't fooled. A project with neither has nothing to guard.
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

Only runs kelve has started count as under way: it says as each starts and ends, on the skills page ("kelve is checking, 1 of 2 runs done") and in home's jobs line, which says kelve is checking, not your agent. A check waits only for its signal, from your jobs session, for a place to run, and for your agent's command line to be signed in. A run counts as done only when it ran to its end. From the moment a check is stopped, by Stop the check, by turning checks off in Settings, or by `kelve setup --remove`, till its runs' processes are gone, both say "Stopping the runs", never that kelve is comparing them; then that it stopped, and its parts aren't checked yet. A check whose signal no jobs session has taken up for an hour and a half puts its part back till one does.

**kelve starts your agent for checks.** A run is an unattended agent with a shell and your sign-in, so kelve starts it, and only with your yes: `kelve setup` asks, as it does for the hook, "Let kelve start your agent for skill checks and comparisons? Each run starts inside your agent's own sandbox, on your plan." When your agent runs setup, as the installer has it, that's your yes, as for the hook. Settings shows it, under Skill checks, and turns it off; `kelve setup --remove` takes it away. Off, checks don't run, and the skills page says so, with how to turn it on. The same yes covers comparing a past task's runs with and without your persona (docs/persona.md), and off, those don't run either. kelve never starts your agent for anything else. It starts each run as you, outside any agent's sandbox, so the run has your sign-in and your network: an agent's own command sandbox rightly stops it starting another agent (Claude Code's hides the macOS Keychain, Codex's turns the network off, Gemini CLI and Qwen Code run whole in theirs), so a run started from your jobs session couldn't sign in. Each run's own sandbox confines it.

**What a run starts with.** Your own environment, as your login shell has it, never the one kelve was started with. kelve is most often started by your agent: the installer and `kelve setup` run in your agent's shell, and start kelve in the background, so kelve's own environment is that session's (for Claude Code: `ANTHROPIC_BASE_URL`, `CLAUDECODE`, `CLAUDE_CODE_…`, `CLAUDE_AGENT_SDK_…`), and an agent started with those can't sign in. So kelve asks your login shell (`SHELL`) for its environment, the way editors do, the first time it needs it and again when a run can't find your agent: started with almost nothing (who you are, the language you read, a PATH of the usual places, your temporary folder), so what it answers with is your profile's, as a login shell and, when kelve has no terminal for it to take, an interactive one (`-l -i -c`, in zsh, bash and fish), within ten seconds, with whatever your profile prints passed over. A key you set in your own shell profile (`ANTHROPIC_API_KEY`, `OPENAI_API_KEY` and the like) is in it, since that's how you sign in, and so is an address of your own for the model. On Windows kelve reads your environment from the registry instead. With no answer, a run starts with that almost-nothing alone. Either way, the variables an agent sets on what it starts, to mark its session, are taken out, for every agent kelve knows (`core::skills::env`): Claude Code's, Codex's (`CODEX_SANDBOX`, `CODEX_THREAD_ID` and the rest), Gemini CLI's (`GEMINI_CLI`, `SANDBOX`), Qwen Code's (`QWEN_CODE…`), Copilot CLI's (`COPILOT_CLI`, `COPILOT_AGENT_SESSION_ID`), Cursor's (`CURSOR_AGENT`), and what Droid, Auggie, Kiro and Qoder give their hooks; never one you sign in with (`CLAUDE_CODE_OAUTH_TOKEN`, `CODEX_API_KEY`, `CLAUDE_CODE_USE_BEDROCK`). The usual places come after your own PATH, and `KELVE_RUN_PATH` before it. The warm build and the blind judge start with the same. Its values are never logged.

**Whether your agent is signed in.** Your agent's command line has a sign-in of its own, which another way of using it, such as Claude Code's desktop app, doesn't share. So before a check's first run kelve asks the agent, where it has a command that answers without a request to a model, so it spends nothing: `claude auth status` for Claude Code, `codex login status` for Codex. What it finds is kept ten minutes. Gemini CLI, Qwen Code, Copilot CLI and Droid have no such command, and Cursor's and Auggie's say nothing kelve can rely on, so those say so in their first run, which ends at once, having spent nothing; a run of any agent that says it isn't signed in is read the same way. The check then waits, not stopped and not counted, and the skills page, home's line and Settings say what to do, with the command to copy: "Claude Code’s command line isn’t signed in on this computer. Run `claude` in a terminal and sign in, then check again." (`codex login`, `gemini`, `qwen`, `copilot login`, `droid`, `auggie auth login`, `cursor-agent login` for the others.) No check starts by itself meanwhile. It carries on once the agent is signed in: when you press Check again, or by itself, within ten minutes when the agent said so itself, and an hour when a run of it did. When the agent's command isn't anywhere a run would find it, the same, saying to install it or put it on your PATH. A token from `claude setup-token` is never asked for here: only for runs that must run apart.

**The model checks use.** A run is told its model, by the agent's own flag (`--model`), so a check never runs on your agent's dearest model just because that's its default. In Settings, under Skill checks, "Check with" offers the models of the agent kelve starts, never another maker's, and uses that agent's own balanced model unless you choose: for Claude Code, Sonnet 5.5, or Opus 5.5; for Codex, GPT-6.1 Sol, or GPT-6 Astra; for Gemini CLI, `flash`, or `pro`; and for every agent, the model your agent uses, in which case a run is told none. Droid's docs list its models and name none as the one in the middle, so it uses the agent's own unless you choose Sonnet 5.5 or GPT-6.1 Sol. Qwen Code's models depend on the provider you set up, Copilot CLI's docs list none for its flag, and Auggie's and Cursor's are found only by asking their command lines, so their checks run on the model the agent uses. A cheaper model makes checks quicker and lighter on your plan, and a part that changes what it does usually changes what the others do too. No run is told an effort: each agent's own. Both runs of a pair and its judge are always on the same model, kept on the check; the verdict says what it was checked with, quietly ("Checked with Claude Code on Sonnet 5.5", "Checked with Codex on GPT-6.1 Sol"), and a part checked again on another model shows the latest.

**One table of agents.** Everything a check needs to know of an agent is one row of one table (`core::skills::runs`, `RECIPES`): its headless command for a run and for a judge, inside its own sandbox; how kelve asks whether it's signed in, or that only its first run can say, and the command that signs it in; the flag it takes a model with, its models, and the one checks use; the flag it takes its effort with; and where it reads a project's skills and your own. The skills page, Settings, home's line, the sign-in message and each run's script all read from it, so adding an agent is adding a row. Which agent checks run in is the one you set kelve up with (`kelve setup`, kept in `check-runs.json`); set up with another, checks are that agent's from then on, with its models and its words.

**From checks to a verified score.** Holding is per model, so what holds in your own checks is true of the model a verified score would use (research/benchmark-design.md, §13).

- **A part holds on the model it was checked with.** The latest check of its text on each model says whether it holds there, so one that changes what Sonnet does and that Opus does anyway holds on Sonnet alone. The model is the one kelve told the run, or, told none, the one the agent itself says it ran on, where it says (Claude Code, Gemini CLI, Qwen Code and Cursor name it as a run starts; Codex doesn't). A part followed in your own work, or checked before kelve kept the model, holds on the model your agent uses. A skill's track counts the parts that hold on one model, the one most of them hold on, and says which, by the model's own name, of any family ("2 parts hold on Sonnet 5.5. 1 more for a verified score.", "2 parts hold on GPT-6.1 Sol.").
- **The gate to a score** is three parts that hold on that model, every part that holds there counting. A verified score is offered on the model your parts hold on; for another, the step before a run asks kelve what holds there (`/api/your-agent/holds`: how many parts hold on that model, and the parts still to check on it), and one action checks them on it: Check, with that model (`/api/skills/{id}/check`, `model`), whatever Settings names.

kelve writes a script in each run's folder, `run.sh`, that makes the copy a repository of one commit (no hooks, no signing) and starts the agent inside its own sandbox, set for that run alone: a full shell to build and test, writes only in the run's copy, its own caches and its own temporary folder, and, where the agent can say so, network only to the package registries (crates.io, npm, PyPI). kelve runs it in a process group of its own, for at most 40 minutes, a few at once (one run in every four cores, between one and four), and ends the group when the check is stopped, checks are turned off, or kelve stops; the check runs again from the start when kelve does. What a run writes is never logged. Its folder goes once kelve has read it.

| Agent | Confined by | Network | On Windows |
|---|---|---|---|
| Claude Code | its sandbox, through settings passed for the run (`--settings`: `sandbox.enabled`, `failIfUnavailable`, `allowUnsandboxedCommands: false`, `filesystem.allowWrite`, `network.allowedDomains` with `strictAllowlist`), file edits in the copy only (`acceptEdits`, `--permission-prompts none`), no web tools | the registries | its sandbox runs only in WSL: checks don't run |
| Codex | `codex exec --sandbox workspace-write`, the run's caches added (`--add-dir`), `/tmp` left out | open: Codex limits it by domain only through a permissions profile | its own Windows sandbox |
| Gemini CLI, Qwen Code | `--sandbox` (Seatbelt on macOS; Docker or Podman on Linux), the run's caches added (`--include-directories`) | open: they limit it only through a proxy of their own | Docker or Podman |
| Copilot CLI | `--sandbox`, and only the project's build and tests allowed (`--allow-tool`) | as its sandbox allows: its hosts come only from its own home | its sandbox, on recent Windows 11 |
| Droid | its sandbox, through settings passed for the run (`--settings`) | the registries, and Factory's own | not documented to hold: checks don't run |
| Cursor | `--sandbox enabled`, with `.cursor/sandbox.json` in the copy | the registries | not reliable yet: checks don't run |
| Auggie | no sandbox: an allow-list in the copy (`.augment/settings.local.json`) lets it read, edit and write, and run only the project's own build and tests (`cargo check`, `cargo test`, the `package.json` test script, `pytest`, and kelve's guards script), never the web; the verdict says so | not limited | the same allow-list |

kelve works out the project's commands from the copy (`core::skills::sandbox::Project`). When a run's sandbox can't start, it does nothing and the check stops, saying what to set up. Where an agent has no sandbox on the system kelve runs on, its checks don't start, and Settings and the skills page say so (`core::skills::runs::runnable`). kelve never has a run go without its sandbox, but Auggie's, held to the allow-list and said plainly. On Windows kelve starts the scripts with the POSIX shell Git for Windows brings, and says to install it when there's none. A blind judge's session only reads, in an empty folder: Claude Code's has its Read tool alone, Codex's its read-only sandbox, and Gemini CLI's, Qwen Code's, Copilot CLI's and Cursor's their sandbox.

An older kelve added one rule to Claude Code's settings so your jobs session could start the runs (`Bash(<runs>/run.sh *)`). It's no longer needed: `kelve setup` takes it out, and says so.

**Fast.** Each task's start commit is exported once, into a base beside the runs (`b-…`), and each run's copy is cloned from it copy-on-write (APFS `clonefile` on macOS, reflinks on btrfs and XFS; a plain copy elsewhere). Before a task's first runs, kelve builds the base warm, once (`cargo test --no-run`, the lock file's install for `node_modules`, a `.venv` from the requirements files), confined by the system's own sandbox (`sandbox-exec` on macOS, bubblewrap on Linux; with neither, the runs start cold), and its output is cloned into each run's copy, so both runs start warm. Each run's caches are clones of yours (Cargo's registry, npm's and pip's caches), so the shared ones are only ever read by a run. The two runs of a pair start at once, and a run waits its turn when the machine is building as much as it can (one run in every four cores, between one and four). Of the relevant tasks, the smaller changes are tried first. Bases go once no run has used them for two hours, three at most, looked at as each check ends and every ten minutes; and the whole folder for runs is emptied, warm builds and cloned caches and all, once no part is being checked, and as kelve stops. The next check makes what it needs again. A kelve whose data is in the system's temporary folder, as a test's is, keeps its runs inside that data (`check_runs::dir_for`), so they go with it.

Checks run unasked, for every new or changed part, whatever taught it, within the runs a week you allow (100 by default, of 40, 100 or 200), or not at all when you turn them off. The one Check on a skill's page checks its parts again, those with a verdict too. What checks find comes back to you where you are: on home, as the next thing to do when a part changed nothing, with the meter beside your agent moving; on the skills page, beside each part; and through kelve's hook, once, so your agent tells you in a line before its next piece of work.

### 5. Your agents get them

- **Through kelve's hook,** at the moment they help, unless your persona is on, when the hook gives its records instead ([persona.md](persona.md)): How you work and the project's skill at the start and as you send a message; a kind's skill when the agent first reads or edits that kind of file. Each once a session, and again after the agent compacts its conversation, where its hook has an event for it: Claude Code, Codex, Qwen Code, Factory Droid and Qoder (`SessionStart` after a compaction) and Kiro (`PostCompact`). Then How you work and the project's skill come at once, and a kind's skill with its next file; what your agent followed last time isn't said again. Gemini CLI, Cursor and Copilot have an event only before compacting, and Augment and Antigravity none, so there your skills aren't given again in that session.
- **Whole while there's room, else in part.** What the hook says at once has a limit: 10,000 characters in Claude Code, as its docs say, and 6,000 in the rest, which document no higher one for those events. When the skills due at a moment don't all fit, each gets an equal share of what's left, the shortest first, so one that needs less leaves the rest to the others. A skill longer than its share is given in part: its title, what it's for, and as many whole parts as fit, under their sections, never one cut short. The parts that matter most go first: those a check found change what your agent does, then those you answered that aren't checked yet, then the rest; and within each, Watch out for, then How you like it, then Steps. A line says how many parts had no room and that the `skills` tool has the whole skill. The rest come at the skill's next moment, as there's room, never a part twice. A skill with no room even for one part is named, and tried again at its next moment.
- **Through MCP:** a new tool, `skills`, in case the hook didn't run.
- **Into each agent's skills folder,** with your yes, as `kelve setup` already asks for the hook. That way your skills work even where kelve isn't running, and in any agent that reads skills.

- **The same in a verified run.** A verified run's agent gets the run's skill the way your own sessions get your skills, from the same code (`core::skills::give`, through `kelve moment --bench`): the same lead and fence, word for word; How you work as the message arrives and a kind's skill on the first read or edit of that kind of file; the same limit for each agent; in part when it's too long, Watch out for, then How you like it, then Steps, as every part in a run's skill held; the rest at its next moment, never a part twice; and again after the agent compacts its conversation, where its hook has the event. There's no kelve to ask in a run, so the line on parts with no room says the agent's skills folder has the whole skill. The lead's sentence on a project's `.kelve/skills` comes only with a project's skill, in a run or not; a run has none. The placebo arm's skill is named for the run's kind of work too, so it comes the same way, with the same words.

Each way sends the same text, the hook only in part when there's no room for all of it: the parts you answered a question with first in their sections, and without the parts no longer sent. A skill with parts not sent is linked into agents' folders as a copy of what's sent (`.sent` in kelve's skills folder), kept in step as checks and edits change it.

### 6. Proof: two scores

**One skill first.** People choose one kind of work to teach first: as they meet their agent, or from home once there's work behind it. It only decides what debriefs ask about first, and everything can still be taught, so a person's parts land close together and can be tested sooner. Proof is a path, three steps: **you teach it**; **it changes what it does**, by skill checks, at 3 parts that work, a first guess to set from real skills; and **it beats a standard agent**, a verified score, offered then and only for kinds with tasks (Rust, for now). Where there are no tasks, the checks are the proof. Your agent's page is offered at the last step, once there's a score to show on it. Then they pick what it gets better at next: what it knows stays, and proof counts from then. A debrief says what you taught that showed in this work, and what happened without it once a check has found that.

**Verified.** On kelve's hosted service, on shared tasks nobody sees in advance. This is the number you can show anyone.

1. Once three parts hold in a skill with verified tasks, you choose what pays (your Claude subscription, or an Anthropic, OpenAI or OpenRouter key), then the model, your agent's own first; the agent follows from the model. Only what kelve.ai really runs is offered: Claude in Claude Code and GPT in Codex, an OpenRouter key paying for either; a Google key is offered once it runs Gemini. You see what it costs before anything goes.
2. The parts that held on that kind of work go to the service, as one skill named for it, with secrets and paths stripped first.
3. The service runs the standard agent and the agent with your skills, on the same model, on secret tasks of that kind. Hidden tests check each run, and a fixed judge scores the rest.
4. The result is dated, a percentage with the agent and model it ran on ("+18% on verified Rust tasks, with Claude Code on Opus 5.5, November 2026"). Shared, its own page, a sibling of your agent's page, says how it was measured: the pass rates with your skills and without, what ran and when, the gain's interval, what the runs cost against those without skills, and whether the gain clears what a placebo skill gains on the bank.

**A score is of what held, on one agent and model.** Not every skill goes, nor skills by name: the parts that held on that kind of work (checked on your past tasks in Rust files, say, or followed in your own Rust work), whatever skill they're in, as one skill named for the kind, so kelve's hook hands it over in the run as the agent works on that kind of file, as it would in your own sessions. So what you call your skills changes nothing, unrelated skills don't distract the run, and no more of yours goes than it needs. It's shown, exactly, before it goes. A skill can have a score on several models, each its own, with its model and date.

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

**Changing its look is a wardrobe.** The way in is the character itself, on Your agent. Everything it could wear is on shelves: what your agent made first, then its colours, whole characters, and each of the robot's parts. Click a thing and it's on, and kept: there's no Save, and Undo takes back one change at a time. One line at the top asks your agent for something new. It draws three to choose from, which join the front of the shelf, and all three are kept. Put one on, and what you type next is about it, "make the brim wider", so your agent changes that drawing, three ways again. While it waits, the line says where it is in the jobs session's words, and with no jobs session, how to start one. What your agent draws too big for kelve's grid is said plainly, "it came out 7 rows tall, and a hat has 4", and you can ask again. Beside the shelves the character stands as it is now, with its moods, its page and a shared score, so you see what others will. It always stands on the page: there's never a tile or a colour behind it.

**Its name** is "Sam's agent" until you give it one, if you do: it's a heading on Your agent that you type into, kept as you type. Nothing else about the agent is shown: not which agent it is, not how long it's been learning.

## Rules that change

kelve's rules (`AGENTS.md`) change in five places. They need deciding and writing before any of this is built.

- **What leaves.** Today: knowledge goes out, work never does. New: nothing of yours leaves, except your skills, to kelve's hosted service, for a verified run you asked for, under its terms. Secrets and paths are stripped first. Your work, messages, edits and tasks never leave.
- **Models and keys.** Today: kelve has no model and no key of its own. New: the app still has none, and every job is your agent's. (Changed 11 November 2026: kelve has a model of its own on the person's key, for its own jobs; docs/architecture.md says how.) The hosted service runs agents on its own keys, for benchmarks only.
- **The shared graph.** Goes. Nothing goes to it, and nothing comes from it.
- **Signing in.** Stays, for one thing only: your account on the hosted service, for verified runs and your page.
- **Starting your agent.** Before: kelve never starts your agent, and runs nothing from what you open. Now: kelve starts your agent only for skill check runs and comparison runs, each inside the agent's own sandbox, with your yes at setup; and a project's own build and tests run only for a check, inside a sandbox, under the same yes (**kelve starts your agent for checks**, above).

## What we keep from kelve today, and what we don't

| Part of kelve today | In this version | Why |
|---|---|---|
| The local service, settings, updates, problem reports | **Keep** | The base everything runs on |
| Pairing your browser with kelve | **Keep** | Stops other websites and programs reading through kelve's local address |
| The job queue and the agent's list | **Keep** | Every new job runs on it |
| `crates/graph-api`, the client and stand-in for the hosted service | **Keep, changed** | Gains the benchmark's and the page's API; the graph's goes |
| `kelve mcp`, `kelve setup`, the installer | **Keep, changed** | New tools: `skills`; `hand_over`, for handing work over; `open`, for kelve itself, what "Open kelve" means; and `set_aside`, for a job an agent can't do properly. (`progress`, which a check's runs used, went when kelve started them itself.) Setup also offers to put your skills in each agent's skills folder, asks nothing about marks, and ends by opening kelve, at home, where you pick what your agent gets better at first. |
| The hook (`kelve moment`) | **Keep, changed** | Catches corrections as you send messages, delivers skills, and knows which worktree is a test run |
| Showing work as it's finished (handoff) | **Keep, changed** | Opens the debrief, and now records what was handed over, to compare with what you commit |
| Notes: with the work, just for you, and for the agent | **Drop** | They don't fit the app. To change the work, you tell your agent |
| Reading changes from git, reading files with secrets masked, fencing | **Keep** | The material for every job |
| `marks.md` | **Keep, changed** | Kept by kelve, never asked for: a plain list of the ideas you know, which "I know this" added to before round two. It says which ideas are new to you, when research explains them. Levels, areas and the rest of v1's shape are gone; of an older file, only `never` is read |
| `kelve marks`, the `marks` and `set_marks` tools, the What kelve marks page | **Drop** | Nothing asks how much to mark any more. Settings no longer lists the ideas you know: what `marks.md` holds from before still goes to your agent, and Delete everything clears it |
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
- **`signal`**, for skill checks: what kelve looks for in code. A check's runs and its blind judge aren't jobs: kelve starts your agent for them itself, with your yes at setup (above, **kelve starts your agent for checks**). They were the `compare` and `judge` jobs until it did.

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

1. kelve sends the parts that held on the kind of work, as one skill, with secrets and paths stripped, with the kind of work, agent and model you chose, and what pays. The service checks them as it does an entry today, and turns away skills that name tasks from the bank.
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
