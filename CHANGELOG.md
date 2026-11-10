# Changelog

What changes in each release of kelve, for the people who run it. Versions follow [Semantic Versioning](https://semver.org): until 1.0, a new minor version can change anything, and its notes say what.

## Unreleased

- **Esc goes home and keeps the question; Skip lets it go.** On a question's page Esc let the question go, and was also the way home, so there was no way to leave and keep it. Now Esc closes the code when it's open beside the question, and otherwise goes home, and the question is there when you come back. Skip, beside the answer's keys, lets a question go: click it, or press S, with Option on a Mac or Alt elsewhere while you're writing.
- **Home's tracks open their skill's questions.** Each skill's track on home opens that skill's questions when it has some waiting, by a click or its key, 1, 2 or 3; with nothing to ask, it opens the skill.
- **Everywhere is now How you work, and comes second.** The skill for how you want an agent to work, whatever the work is, is called How you work. Only what you corrected goes into it, never your agent's own choices, which go into the skill for their kind of work. It's never checked, so every part of it always reaches your agent, and it has no track and no part in a verified score. Its questions are asked after every other skill's. On disk it's still `everywhere`, the name your agents load it by. A skill still titled Everywhere is retitled as kelve starts, and what checks found of its parts is forgotten.
- **Separate pieces of work stay separate.** One commit handed over on a branch whose earlier work had a question you hadn't answered was folded into that work, so a small unrelated fix asked the old question again. Now it's more on the same work only when the branch itself is handed over again, or the commit changes a file that work changed; otherwise it's its own piece of work, with its own question, or none when there's nothing to teach.
- **The code beside a question starts at the top of the page, and the list of files is yours to size.** At full width, the list of folders and files drags wider or narrower, or moves with the arrow keys, and stays where you leave it; folders that hold only one folder share a row, and a long name loses its middle, never its end.
- **kelve's hook reminds your agent to hand work over once.** After your agent said it hadn't finished, the reminder came back whenever a subagent edited files in another folder. Now it's once for each piece of work in a session, until that work is handed over.
- **Changing your agent's look is a wardrobe, and your agent draws three to choose from.** The way in is the character itself, on Your agent, or L. Everything it could wear is on shelves, what your agent made first; click a thing and it's on, and kept, with Undo in the corner: Save and Cancel are gone. One line asks your agent for something new: it draws three ways, all kept on the shelf and marked New, and once one's on, what you type next changes it in words. The line says where your ask is in the jobs session's words, and how to start a session when there's none. What it draws too big for kelve's grid is said plainly, with Ask again. Surprise me picks from every shelf, and its page and a shared score show the character beside the shelves as it changes. Its name is typed in place on Your agent, as a heading, never a field, so a password manager leaves it alone. The `draw` job's answer is now `drawings`, a list of up to three.
- **Your agent lists what kelve can score.** A line each for Rust, Python and TypeScript: the ones you have a skill for are yours, Rust starts a skill, which gives it a track, and Python and TypeScript say Coming, since kelve.ai has no tasks for them yet.
- **kelve starts your agent for skill checks itself, with your yes.** A check's runs started from your jobs session couldn't sign in: an agent's own sandbox rightly keeps a sign-in and the network from anything it starts. Now kelve starts each run, as you, inside your agent's own sandbox, on your plan, and its blind judge too, and says how far it's got on the skills page and home ("kelve is checking, 1 of 2 runs done"). `kelve setup` asks first, as it does for the hook; Settings, under Skill checks, and `kelve setup --remove` turn it off, and off, checks don't run. Each run builds its change and runs the project's tests as its last step, inside the same sandbox. Your jobs session no longer gets compare or judge jobs, `kelve check prepare` and `kelve check collect` and the `progress` tool are gone, and setup takes out the rule it added to Claude Code's settings for the runs. On Windows, Claude Code's, Droid's and Cursor's checks don't run, since their sandboxes don't hold there yet, and kelve says so. And checks no longer fill the disk: what a check leaves in the temporary folder, each task's copy with its warm build and its clones of your package caches, is swept as each check ends, and all of it goes once no part is being checked, and as kelve stops.
- **kelve shows only the work your agent hands over, for its debrief.** It no longer opens a folder, a file or some files, and `kelve open <path>` and `kelve diff` say so and what to do instead; `kelve open` alone still opens kelve. Your agent hands its work over as before, as its branch since its base or as a change, and outside a git repository it isn't asked to, since there's nothing to hand over. A link to something opened before leads to its debrief, or says kelve doesn't show it any more.
- **Pages load light.** The script every page loaded carried an editor and the grammars of 57 languages, 599 KB gzipped; home, skills and settings now load 233 KB, and the editor and each grammar come the first time something's written or code in that language is shown. kelve's answers and the app go gzipped too.
- **When kelve stops answering, the page says so.** A page that already showed something kept showing it and said nothing when a fetch failed; now one quiet line under the top says kelve isn't answering, or what it said, until it answers again. A burst of changes fetches a page once, not once a change.
- **Work handed over waits while you meet your agent.** A handover that came while you were on the first screen moved you to it and lost the name you'd typed. Now you finish meeting your agent, and home says what came, with the way to it.
- **The example starts at home, and a phone's header is one row.** `#/example` on its own showed nothing; it's the example's home. On a phone, Docs are a line in Settings, About, and Settings is its gear, so the top of the page is one row.
- **Your skills reach your agent at the start of a session on a busy computer.** kelve's hook waited 200 ms for the skills a session starts with, and what it missed it never said again; the first moment of a session now waits 500 ms.
- **`kelve setup` run by your agent says what it did.** With no terminal to ask in, it says it took installing kelve as yes to its hook and to linking your skills, and names each skill linked and where. On Windows without Developer Mode, it links with a directory junction.
- **Your agent's status on home is true to what it's doing.** Home said Working for two minutes after any call your agent made to kelve, and Waiting for you whenever anything was on the page, so an agent at work without calling kelve read as resting, and one that had just handed over read as working. Now kelve's hook tells home as your agent starts on what you asked, uses a tool, hands over and finishes, session by session. Waiting for you means something waits on you: a debrief, a check, a question. Otherwise, All set.
- **What your agent drafted on a correction is a draft.** The page for something you corrected opened with your agent's words already in it as yours, so teaching it, or typing after it, taught them. Now you start from nothing; its draft sits greyed under the correction, with Start from what I'd do; and taken as it stands, it isn't yours to teach yet. A correction from an earlier piece of work says which.
- **What your agent learns from a correction is a rule, kept with the kind of work.** A correction taught every time could reach every session under your message as its heading, with the evidence glued on, in the skill for everywhere. Now a part's heading is the rule and its body the why, kelve holds your agent's answer to that and sends it back once with what to fix, and the correction goes to the kind of work you were on.
- **Checks aren't forgotten when a skill is rewritten.** Adding a part to a skill could reset the checks of the parts already in it, and run them again. Now a part's words are hashed one way wherever they come from, and only a part whose words changed is checked again.
- **One word for where a part stands.** Works, Changed nothing, Failed and Held, on the skills page, a part, the end of a debrief, Your agent and home's timeline. Your agent's legend is a key drawn once, and each square says its word.
- **Your skills go to kelve.ai only as you've seen them.** The offer lists every file that would go; asking for an estimate now carries a digest of that list, and is refused if a skill changed since you looked. The screen says the skills go when you start the run, for an estimate you confirm before anything runs.
- **Small things set right.** I could have… reads as prose. ⌘↵ goes on after you ask for an explanation. The ending says once where what you taught went. Only here, or every time? has its two answers under it. Not now, to picking what your agent gets better at first, holds a week. Settings › Your agent says Name it until you have. A project's skills are called the project's, not yours. Two settings changed together both hold.

## 0.1.12, 3 November 2026

- **Your agent commits what kelve keeps in your project.** `.kelve/` holds what's been read, so no one on the project reads a file twice, and the notes left with the work. Nothing told your agent, so it might leave it out of a commit or add it to `.gitignore`. Now kelve's instructions tell it to commit `.kelve/` with the work, and never ignore it. Whether what's read is kept there is still yours to choose, in settings.

## 0.1.11, 3 November 2026

- **Lessons are about what your agent was working with.** kelve took the first word of every line of a command for a program your agent ran, inside quotes and heredocs too, so words from a commit message or a script, such as "backdoor" or "availability", were offered as what a lesson could be about, and looked up in the graph as programs. Now it reads a command as the shell does, and only programs count. What it had kept that way is let go, and kept again as your agent works.
- **A lesson's problem is the error, not where to read about it.** For a Rust error, kelve could take rustc's "For more information about this error" for what failed. Now it takes the error itself.
- **Replaced work is what your agent took out, not what it added.** Growing a list, or changing a count or a word, counted as replacing work, and what was replaced was shown as lines from all over the file joined together. Now only lines that went count, and the first way and the second are shown change by change, each with the line above and below.

## 0.1.10, 3 November 2026

- **Every text file reads plainly, and 57 languages are coloured.** A file in a language kelve didn't know, such as Terraform, had no Plainly switch and no colours, and your agent read it as prose. Now everything but Markdown and plain text reads as code, plainly or not, and kelve colours 57 languages, up from 22, in files and in what entries quote. Full, Quiet and None now hold for code in entries too.
- **Your agent answers questions about kelve from kelve's docs.** Asked what kelve does, how to set it up or what it sends, your agent had to guess or search the web. kelve's instructions now tell it to read kelve.ai/llms.txt, which lists every page of the docs, and answer from the pages that cover it.

## 0.1.9, 2 November 2026

- **Your agent writes what it learned.** After a stretch of failures it got past, kelve asked your agent to take "kelve's next job", which handed it whatever came first on the list, so no lesson was ever written. Now kelve names the lesson's job, your agent takes that one straight away, while it remembers, and no other agent can take it. One not taken within six hours is let go, since a later agent can't know what was learned.
- **Your agent's work is read as what it changed, not everything since your main.** kelve read a branch from where it left your local `main`, which agents rarely update, so a change showed every file merged since and had to be opened again. Now, when your local `main` is behind the remote's, kelve reads from where the work left the remote's. It still fetches nothing.
- **One tab for each thing kelve shows.** Each time your agent showed its work again, kelve opened another tab, so you ended up with several of the same thing at different stages. Now the new tab takes the old one's place, where you were in it, and the old tab closes. One you've moved around in can't close, so it says it's open in a newer tab; one holding a note you haven't kept stays as it is.
- **The example is a change big enough to need kelve.** It was about 120 lines over 7 files. It's now 1,194 lines over 21 files, in seven parts, from retries with jitter to a reconciler.

## 0.1.8, 2 November 2026

- **A part read plainly shows its ideas beside its code and its text.** Show the code and Show the text named each idea under its lines, inside the text column, which made the code harder to read. Now they're drawn as the file is, each idea in the margin beside its lines, across the page's whole width; on a phone, under them, as before. What your agent said leaves the bar: it's on the change's own page.
- **The example's entries read as real ones do.** The ideas you open first in the example were a key sentence and a few paragraphs. Now they're the shared graph's own entries, with their parts, figures, sources and lessons.
- **What your agent opens gets read, the way in first.** An agent could open its work in kelve and move on without reading it, and once something else was opened, what it left waited until you opened it again. Now, as its turn ends, kelve's hook asks it to finish reading what it opened, unless you asked it not to. kelve's hook adds kelve's open tool to what it watches, and brings itself up to date when kelve starts.
- **Your agent isn't told there's no more while kelve is still getting the next part ready.** After an answer, kelve waited five seconds for what came next, so the next part of the way in, or a folder's page waiting on its files, could come after your agent had stopped. Now, working on one thing, it waits for that thing's own work, and if it's still running, tells your agent to ask again.
- **Your agent is asked to show only its own work.** Working in a worktree inside your project, as agents' apps make them, it was asked to show work another agent had done elsewhere in the project. kelve took the whole project for the folder it worked in. Now a worktree is its own folder.
- **From the graph says what the shared graph gave.** It counted the entries kelve holds, wherever they came from, and named your agent by its product. Now it says only how many of the ideas in a change already had an entry in the shared graph, and calls your agent your agent.
- **kelve says what's waiting for your agent, not that it isn't working.** When nothing was taking your agent's list, the reader said your agent wasn't working, even while you were using it. kelve knows only that your agent hasn't asked it for anything lately, so now it says it's waiting for you to ask your agent, with what to say.

## 0.1.7, 2 November 2026

- **Your agent shows you its work when it's finished it, committed or not.** It waited for a commit, a push or a pull request, so work left uncommitted wasn't shown. Now, as your agent's turn ends having changed files you haven't seen in kelve, kelve's hook asks it to show them, if the work's done and worth showing.
- **The same work is one thing in kelve, kept up to date.** Your agent shows its work as its branch, committed or not, so showing it again brings it up to date rather than adding another. In a folder that isn't in a git repository, it shows the files it changed, as they are now, and showing them again does the same. Committing, pushing or opening a pull request for work you've seen since it last changed opens nothing more.
- **Reading the graph quickly is no longer taken for a day's reading used.** The shared graph asks anyone reading a lot at once to wait a second, and kelve took that for the day's limit: it said the day's reading was used and stopped reading until midnight UTC. Now it waits as asked and reads on.
- **Entries open quickly while your agent is busy.** kelve asked the shared graph about each entry it was checking so often that opening one waited its turn, and an entry the graph had could go to your agent to write again. Now it asks less often the longer a check goes on, and soon about an entry you have open.
- **A file's page opens at once.** What uses the file shows straight away, while kelve works it out afresh behind it.
- **Opened lately stays short.** Each item says whether it's a change, a folder or a file, and shows at most three ready entries.
- **From the graph says what each count counts:** how many of the ideas were already in the graph, how many your agent wrote, and how many have no entry yet.

## 0.1.6, 1 November 2026

- **An entry for an idea the graph has merged is followed, not lost.** The shared graph merges an idea it finds is the same as another, and takes your agent's entry under the one that stays. kelve looked for it under the old one and said the graph hadn't taken it. Now it follows the entry to the idea it's under.

## 0.1.5, 1 November 2026

- **Fixing an entry no longer stalls on what was already checked.** A fix must keep each claim the shared graph already checked word for word, with its quotes, but kelve gave your agent those claims without their quotes. Your agent had to guess them, and a fix could close before it was taken. Each claim now comes with its quotes.
- **Your agent's claims hold more often.** It keeps a page's "usually" and "by default", names a person or organisation only when the quoted sentence does, and starts a quote where its sentence starts, not at the heading beside it.

## 0.1.4, 31 October 2026

- **Signing in agrees to the shared graph's terms as it serves them.** kelve went by the terms it was built with, so when the graph's differed, signing in didn't agree, and agreeing in settings still counted as not agreed: nothing you wrote was added. Now kelve goes by the graph's terms, and what it held until you agreed is sent once it can be.
- **What the graph would turn away goes back to your agent first.** kelve checks a whole entry as the graph does when your agent hands it in, so a stray web address or an empty description is fixed then, not lost at the graph.
- **Your agent hears back in time.** Handing in an answer runs its own work first, and kelve replies within 15 seconds however much else is waiting. Your agent no longer hears that kelve didn't answer, when it had.
- **A day's reading of the graph, used, is said plainly.** kelve said to sign in; now it says the day's reading is used, waits for the reset at midnight UTC without asking the graph again meanwhile, and keeps the work waiting on it rather than giving up.
- **A seventh kelve tab loads.** Each tab kept a connection open, and a browser keeps six to one address. A tab you can't see now lets its connection go, and catches up when you come back to it.
- **Your agent's kelve tools outlive a reinstall.** Reinstalling kelve while your agent ran left its kelve tools turned away, or unable to start kelve, until you reconnected them. Now they read kelve's new secret and start the kelve that's installed, and say when they've outlived an update.
- **Entries are written for anyone, in any language.** Your agent explains an idea as it is everywhere it's used, not only in the language of the work it met it in.
- **The hint about squares points at the Files tab.**

## 0.1.3, 30 October 2026

- **Setup's arrow keys work when the installer runs it.** On macOS, installed with `curl … | sh`, the keys came out as `^[[C` and setup fell back to typing. If keys can't be read, typing a choice now takes the choices' place.
- **Your agent is told to show its work however it commits.** kelve's hook missed a commit or push run with other commands, a value in quotes before git's command, a folder given from `~`, and the branch a pull request names. It reads the whole command now, as the shell does.

## 0.1.2, 30 October 2026

- **Your agent shows you its work as it hands it over.** When it commits, pushes or opens a pull request for work you haven't seen, kelve's hook has it open that work in kelve, without being asked, once for each commit. It used to wait until the agent merged, which is after work is reviewed.
- **Setup's choices take the arrow keys,** and a command in backticks is never split across lines.
- **Setup puts a stale connection right.** An agent connected with kelve settings of its own, such as another graph from developing kelve, is connected afresh, and setup says so.
- **A note done stays done.** Marking a note done took its jobs off your agent's list a moment later, which could take off the job asked when the note's words changed back. It's done before kelve says so now.
- **`kelve update` on Windows waits out a busy file.** Windows holds a program just written while Defender reads it, and putting it in place then could fail; kelve tries again for up to two seconds.

## 0.1.1, 30 October 2026

- **The command line keeps its secret safe.** It sends it over https anywhere, and over plain http only to this computer; given a plain http address elsewhere in `KELVE_URL`, it says what to do instead.
- **What an agent learned is asked for, even on a fast machine.** A command that passed in the same millisecond as the failure before it now counts as getting past it, so the turn's end asks what was learned.

## 0.1.0, 30 October 2026

The first release.

- **Read it in order.** Your agent finds the way in to what it opens, a change, a repo or a folder: what it is, then each file in the order that lets the next build on it, and reads along the way.
- **Every part, in plain words.** A file's page says what it's for, then each part by its goal, in the order things happen, with what it did before. kelve checks every part against the lines it explains.
- **Anything your agent opens:** code or words, a repo, your notes, one file, or just what your agent did.
- **Every idea, down to first principles.** Each idea is marked beside the lines that use it, and its entry opens beside the work, from the shared graph, leading to the ideas it rests on.
- **Lessons.** What an agent learns the hard way is checked by the shared graph and given to the next agent as it works; kelve shows which it was given, and whether each held.
- **Your agent does the reading,** on the model and plan you already have: kelve has no model and no key of its own. Claude Code and Codex show you their work before they merge it.
- **Notes,** just for you, kept with the work, or for your agent to pick up the next time you message it.
- **Installing and updating:** `kelve.ai/install.sh` and `kelve.ai/install.ps1`, which check what they download against the release's checksums, and `kelve update`.
