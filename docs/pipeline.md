# The pipeline

kelve gives your agent one kind of thing about how to work: a line. This page says what a line is,
how kelve makes one from a flow you wrote in the sandbox or from what you said your agent should
have done instead, and the three forms it's said in. The moments your agent is given lines at, on
each agent, come with the next step of 0.2.0.

## The line

```text
When <a cue the agent can see, in the words it will appear in>, <one action, said to the agent>,
rather than <what it would otherwise do>[, unless <the exception>].
[Their reason: <your reason, a dozen words or so, only if you gave one>.]
```

One sentence, 20 to 35 words (a few more with an exception), then your reason as a second short
sentence. It's said to the agent as an instruction, never as a fact about you. It has no always,
never, must or capitals, and a mood ("when unsure") is never a cue.

kelve keeps each line whole (`core::line::Line`, `store::lines`):

| Field | Holds |
|---|---|
| `when`, `act`, `rather`, `unless`, `reason` | the parts, kept apart so each can be matched, shown and given |
| `sentence` | the sentence written from the parts: the same words everywhere |
| `said` | your own words it came from: the lines of your flow, as you wrote them, or what you wrote instead. Never changed; a line found to say the same again gains your new words |
| `trait` | a few words for the quarters: "Asks when the ask is unclear" |
| `area`, `origin` | the area, and where it came from: a task and the lines of your flow, or a moment of a real session |
| `last` | what your agent did the last time, from real work only. A made-up task never stands in for it |
| `triggers`, `situations` | when it applies: patterns for files, a tool and a command, and plain sentences, for finding its moment |
| `state` | active, replaced by another line, or removed. A line is never overwritten |
| `used` | how many times it was given, and when it last was |

## How a line is made

From a task in the sandbox, once a run of it reaches its last `say` (`core::learn`, `server::jobs`):

1. **kelve finds the partings, in code.** Your flow and Standard's run in the same world, and are
   compared by what happened:
   - at each thing that happened, your block for it against Standard's;
   - in each stretch of the work (before the first edit, before the first run, before saying it's
     done, and the last `say` itself), the steps you took that Standard's didn't: what you read,
     edited or ran, by kind, and what you said, asked and thought, word for word.

   Each parting keeps its cue (when it was, and what came back just then), what your flow did,
   what Standard's did, your reasons (a `#` comment, or "because", "so that", "in case", on those
   lines or just above them), and the lines of your flow. A parting whose steps Standard's run has
   too, only in another stretch, is only order, and is never sent as a wish.
2. **kelve's model writes the lines** (`learn`, on your key), shown the task, both flows, the
   partings and the lines you already have. For each parting it writes a line, or says it's only
   order, or that one of your lines already says it (then that line gains your new words). When a
   new line says the opposite of one you have, it replaces it: the old one is kept, marked
   replaced. You never have two lines on one cue.
3. **kelve checks every line in code** (`core::line::check`) before it's kept: the length; a cue
   the agent can see; one action; a "rather than"; no always, never, must or capitals; a reason only
   if you gave one, in your words; no name, path, command or number that isn't in your flow or the
   task; and none of the made-up task's own words (its people, its files, its subject, listed in
   its `nouns`), so the line carries to real work. What fails goes back to the model once, with
   why. What fails again is dropped, and its parting kept to learn from later.
4. **kelve's model says when each applies** (`situations`): patterns for the kinds of file, tool
   and command it's about, and three to five plain sentences of when it comes up.

What is never kept: anything you left out (leaving something out is never read as a wish), and
anything from a run that didn't reach its end.

From a real session, "instead" makes a line the same way (`instead`): the line of the session you
wrote it under, as the log shows it, a few lines round it with secrets taken out, and what you wrote, checked against what you wrote and that
moment. It's the one job that sends your real work to your model's provider.

## The three forms

The sentence is the same in each (`core::line::render`):

- **As a session starts**: the sentence, with no reason. One line each, as many as fit in about
  1,500 characters, under kelve's lead, which says whose they are and that the agent follows them
  unless what you've just asked says otherwise. The character's paragraph comes first
  (`core::character`): its name, what you wrote in "Who is Dot?", and how you word things in your
  flows, for how your agent talks.
- **At its moment**: the sentence, then "Their reason: …", then your own words when they're short
  and add something, then "Last time: …" only when there is a real last time.
- **In the quarters**: the trait. Opened, the sentence, where it came from, your words and the
  date.

## kelve's model's jobs

Everything kelve needs a model for is a job for the model you chose, on your key
(`core::instructions`, `server::jobs`). Each has its instructions by version, its material fenced
and stripped of secrets, and an answer whose shape and content are checked in code before
anything is kept.

| Job | Sent | Answers |
|---|---|---|
| `learn` | the made-up task, your flow, Standard's, the partings | a line for each parting, or "only order", or "the same as line N" |
| `instead` | one line of a real session as the log shows it, a few around it, what you wrote | a line |
| `situations` | lines | when each applies |
| `look` | your description of the agent | an 11 by 11 grid and three colours |
| `voice` | the character, an episode's beats | what the agent says aloud in that episode |
| `alone` | your lines, the character, an unseen task | the agent's own flow for it |

Each is called directly, while you wait. With no key, kelve says so (`needsKey`, which the app
uses to ask for one right there) and keeps the job waiting; once a key is given, what waited is
done. After a failure, a job is tried again from the same small queue (`store::jobs`). Nothing
else waits there.

No test calls a real model: a stand-in answers every job in its shape, with the words in
`web/e2e/model-answers.json` (`web/e2e/model.ts`, and `crates/server/tests/common/model.rs` for
the server's tests).

## The moments

Which moments your agent is given lines at, through which channel on each agent, and against
nagging: written with the next step.
