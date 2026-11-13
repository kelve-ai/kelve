---
name: write-an-episode
description: Write or change an episode in kelve's content/episodes/ (episode.json), checked with kelve-author. Use when asked to pitch, draft, fix or extend an episode, its forks, its endings or what Dot says in it.
---

# Writing an episode

An episode is a short scene out in the world, with Dot in it, watched and never played. It makes
its point by what happens: every standard agent does the same thing, and where Dot learnt
something, or has a character, it goes another way. Its forks are those places.

Read first: `docs/tasks.md` (the Episodes section, and kelve-author's), and
`content/episodes/the-same-table/episode.json`, the made one. Every kelve-author command prints
JSON when piped, and exits 0 when all is well, 1 on problems, 2 when used wrongly.

## 1. Pitch, and pick

Write the pattern, not the event: "the week every email got the same three bullet points", not
a headline. A goal for Dot, a set, what every standard agent does, and three or four forks, each a
kind of moment the sandbox teaches (an unclear ask, a problem beside the job, a quick way against
a proper one, saying it's done). Offer Nathan a few short pitches; he picks one.

## 2. Scaffold

```bash
kelve-author new episode <id> --title "…" --dry-run
kelve-author new episode <id> --title "…"
```

It writes `episode.json` and lists it in `episodes.json` (one listed as coming keeps its title and
stops being coming). Reuse sets and cast from earlier episodes where you can: new art is the slow
part.

## 3. Draft

The beats in order: lines told (`say`), Dot's voice (`hello`, `bye`, `likes`, `hates`, `wrong`,
`praised`, each with a `flat` line for no character), and forks, each with its named ways and
Standard's. Then the endings, the first that holds: Standard's own (`"standard"`: the number of
forks) first, the last holding always. `{name}`, `{says}`, `{likes}`, `{hates}`, `{wrong}` and
`{praised}` fill in; nothing else does.

Never a real company, product, person, place or date. No exclamation marks in what's told (an
emote `!` in a show is stage direction). Who is the joke on? Standard, the sameness, or Dot: never
a kind of person, never a real one.

## 4. Check every way through

```bash
kelve-author check <id> --json
kelve-author episode check <id>
```

`episode check` plays every persona through every fork (256 ways through "The same table") and
says how the endings spread. Every ending must be reached; every fork going Standard's way must
end on Standard's ending; an ending reached by fewer than 2% of ways, or more than 70%, is worth
a look; a fork whose way never changes how it ends is said. It also says how long a way through
takes, read at an easy pace (aim for 40 to 90 seconds), and that every `{…}` fills in.

## 5. Hand it to Nathan

He reads every path, and is the only judge of whether it's funny and kind. Show him the spread,
the shortest and longest ways through, and anything you weren't sure of. Commit only when he asks.
