# Changelog

What changes in each release of kelve, for the people who run it. Versions follow [Semantic Versioning](https://semver.org): until 1.0, a new minor version can change anything, and its notes say what.

## 0.2.0, not yet released

kelve starts again. It now makes your coding agent work the way you do: you show it how you'd work through small tasks, and kelve gives your agent the difference as it works, whichever agent it is.

- **The sandbox.** Small tasks, in areas, each a short file you write as a flow: plain steps (`read`, `ask`, `edit`, `run`, `say`) and blocks for when things go wrong (`when a test I didn't write fails:`). Run it with ⌘↵ and see what happens beside it, a line a step. When something happens your flow has nothing for, the run stops and offers the block a standard agent would write: tab keeps it, or write your own. The first task, "Your first flow", teaches the language as you write it. Every task has its what-ifs, and "Beside Standard's", your flow beside the one Standard's agents all write.
- **Your persona.** Where your flow differs from Standard's, kelve keeps a line, in one sentence: when this happens, do that, rather than the other, with your reason. Your model writes it, on your key, from made-up tasks only; kelve checks every line before it keeps it. "Who is Dot?" is your agent's character: how it talks, what it likes. The quarters show both, the words a session starts with, and turn Dot on or off in each agent.
- **The pipeline.** kelve's hook gives your lines to your real agent at the moments they apply: as a session starts, when you ask for something one is about, before it touches a file or runs a command one is about, to a subagent as it starts, and once before it says it's done, with what the session shows. It works whether or not kelve's app is open. Twelve agents through hooks and MCP, five more through MCP alone; `ask_kelve` lets any of them ask what you'd want.
- **The log.** Every session of your agent's, as a flow, with each reminder where it was given, filled out from the agent's own file where kelve can read it. Under any line of the agent's, write what it should have done instead, and kelve keeps a line from that too. It updates by itself while it's open.
- **Outside.** Dot out in the world, in episodes, talking as "Who is Dot?" says.
- **kelve's model, on your key.** Anthropic or OpenAI, chosen in settings, and asked for the first time something needs it, right there. What waited for it is done once it's given.
- **Opening kelve.** `kelve` opens it, signed in; `kelve log` opens the newest session. It stops by itself once no tab has been open for 15 minutes, and a tab left open says so.
- **One command to put kelve in and take it out.** `kelve setup` connects your agents, kelve's hook and its MCP server in each one's own settings, and asks about reasoning summaries; `kelve setup --undo` takes out all of it.
- **A fresh store.** The one an older kelve made is moved aside, untouched, as `kelve.0.1.db` beside it, and `kelve status` says so once, with how to delete it. Keys you gave an older kelve aren't carried over.
- **What went.** The reader: reading a folder, a file or a change plainly, with the ideas it rests on marked. The shared graph's entries, and adding to them. Handing your agent's work over to be shown in kelve, and the hook's reminder to do it. kelve's jobs for your agent (`next_job`, `hand_in`, `set_aside`, the jobs session, `/kelve-jobs`, `kelve job`, `kelve kept`), skills and their files, notes left for your agent, lessons and `marks.md`. kelve's MCP tools but `ask_kelve`. The notice of a newer kelve given through the hook: Settings, About, says so. `kelve diff`, `kelve hook`, `kelve marks`, `kelve notes`, `kelve worktree`, and the reading settings. Running kelve elsewhere: sign-in links are only opened in your browser.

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
