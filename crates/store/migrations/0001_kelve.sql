-- kelve 0.2.0's store, made fresh. A store an older kelve made is moved
-- aside, untouched, as kelve.0.1.db, and this one is made beside it
-- (`migrate_file`). Times are milliseconds since 1970, UTC.

-- Settings, as JSON: kelve's own row.
create table instance (
    id integer primary key check (id = 1),
    settings text not null default '{}',
    updated_at integer not null default (cast(unixepoch('subsec') * 1000 as integer))
) strict;

-- Keys kelve keeps, sealed with the install's key: the one for kelve's
-- own model.
create table secrets (
    name text primary key,
    value blob not null,
    updated_at integer not null default (cast(unixepoch('subsec') * 1000 as integer))
) strict;

-- Signing a browser in, as hashes.
create table sign_in_links (
    hash blob primary key,
    expires_at integer not null,
    used_at integer
) strict;

create table browser_sessions (
    hash blob primary key,
    created_at integer not null default (cast(unixepoch('subsec') * 1000 as integer)),
    last_seen_at integer not null default (cast(unixepoch('subsec') * 1000 as integer)),
    expires_at integer
) strict;

-- Work done in the background, debounced by key, retried with a growing
-- wait: the hourly tidy, and kelve's model's jobs that must outlive the
-- moment, those waiting for a key and those tried again after a failure.
create table jobs (
    id integer primary key autoincrement,
    kind text not null,
    key text unique,
    payload text not null default '{}',
    run_at integer not null,
    attempts integer not null default 0,
    locked_at integer,
    -- Asked for again while it ran: it runs again then, instead of going.
    again_at integer,
    last_error text,
    -- Waits for a key for kelve's model: it runs once one is given.
    for_key integer not null default 0,
    created_at integer not null default (cast(unixepoch('subsec') * 1000 as integer))
) strict;
create index jobs_ready on jobs (run_at) where locked_at is null and for_key = 0;

-- What an agent that can't be given text at the moment gets at its next
-- call. Kept a day.
create table held_for_agent (
    id integer primary key,
    session text not null,
    text text not null,
    at integer not null
) strict;
create index held_for_agent_session on held_for_agent (session);

-- What a subagent was asked, kept from the call that hands it the work
-- until it starts, when the lines matched to it are given. Kept a day.
create table briefs (
    id integer primary key,
    session text not null,
    -- Its kind, as the agent names it: "Explore".
    kind text not null default '',
    brief text not null,
    at integer not null
) strict;
create index briefs_session on briefs (session);

-- The session log, kept a month: each session's events in order, as
-- kelve's hook saw them.
create table session_events (
    session text not null,
    -- The agent, as its hook names it: "claude".
    agent text not null default '',
    -- Its place in the session, from 1.
    seq integer not null,
    at integer not null,
    -- `prompt`, `tool`, `turn_end` or `compacted`.
    kind text not null,
    -- The tool call's id, as the agent names it, to tell it in the
    -- transcript.
    call text,
    tool text,
    input text,
    -- `ok` or `failed`, for a tool call whose event said.
    ended text,
    -- How much its result held, in characters.
    size integer,
    -- The first lines of what a failed call said.
    error text,
    -- The person's message, or the agent's last message of its turn.
    text text,
    -- The folder the agent was in.
    cwd text,
    -- The subagent it happened in, by the agent's id for it.
    subagent text,
    primary key (session, seq)
) strict;
create index session_events_at on session_events (at);

-- Where each session's agent keeps its own transcript.
create table session_transcripts (
    session text primary key,
    agent text not null default '',
    path text not null,
    -- When the hook last named it.
    at integer not null
) strict;
create index session_transcripts_at on session_transcripts (at);

-- The newest release kelve heard of.
create table updates (
    id integer primary key check (id = 1),
    checked_at integer not null,
    newest text,
    line text
) strict;

-- The person's persona: the name they gave it (none until they do), its
-- character as they wrote it in its file and as kelve's model compiled it,
-- and its look, as kelve's model drew it from their description.
create table persona (
    id integer primary key check (id = 1),
    name text not null default '',
    character text not null default '',
    character_at integer,
    -- The character compiled from what they wrote, as JSON
    -- (`core::character::Compiled`): its core and each key's phrases, with
    -- the file it came from. The keys found by words keep their examples
    -- in `examples`.
    compiled text,
    compiled_at integer,
    -- Their description, and the look as JSON (`core::character::Look`).
    look_described text not null default '',
    look text,
    look_at integer
) strict;

-- The persona's lines (`core::line::Line`), each given through kelve's
-- hook at the moments it applies. A line is never overwritten: one another
-- replaces is kept, marked so.
create table lines (
    id integer primary key,
    -- Its parts: the cue, the action, what it replaces, the exception and
    -- their reason.
    cue text not null,
    act text not null,
    rather text not null,
    unless text not null default '',
    reason text not null default '',
    -- The sentence written from them: the same words everywhere.
    sentence text not null,
    -- The person's own words it came from, as a JSON list. Never changed;
    -- a line found to say the same again gains the new words.
    said text not null default '[]',
    trait text not null default '',
    area text not null default '',
    -- Where it came from, as JSON (`core::line::Origin`).
    origin text not null default '{"kind":"unknown"}',
    -- What the agent did the last time, from real work only.
    last text not null default '',
    -- Plain sentences of when it comes up, as a JSON list.
    situations text not null default '[]',
    -- The moments it's given at, from kelve's vocabulary
    -- (`core::moments`), as a JSON list of their names: `["run/tests"]`.
    -- None for a line found only by the words of what's said
    -- (`core::matching`), with the examples kept for it in `examples`.
    moments text not null default '[]',
    state text not null default 'active'
        check (state in ('active', 'replaced', 'removed')),
    replaced_by integer references lines (id),
    state_at integer,
    -- Times it was given, and when it last was.
    given integer not null default 0,
    last_given integer,
    made integer not null
) strict;
create index lines_state on lines (state);

-- What's matched by meaning to the words of a moment (`core::matching`),
-- by owner: a line (`line/12`) or a key of the character's file
-- (`character/when_praised`). Never shown.
create table examples (
    id integer primary key,
    owner text not null,
    -- `fires`: a moment it applies at; `not`: a near-miss, a moment on a
    -- neighbouring topic where it doesn't; `situation`: its own words of
    -- when it applies (a line's situations and its sentence).
    kind text not null check (kind in ('fires', 'not', 'situation')),
    -- Whose words a moment is in: `you`, `agent` or `brief`; '' for a
    -- situation.
    voice text not null default '',
    text text not null,
    -- Its vector from kelve's model (`core::embed`), as little-endian
    -- f32s, and that model's id: made again when the model changes.
    vector blob not null,
    model text not null
) strict;
create index examples_owner on examples (owner, kind);

-- Each owner's floor: the lowest score it's found at, set from its
-- examples, its near-misses and kelve's bank of ordinary moments
-- (`core::matching::floor`), by the model named. Where there's none, or
-- it's another model's, 0.40 stands in until it's set again.
create table floors (
    owner text primary key,
    floor real not null,
    model text not null,
    at integer not null
) strict;

-- What each session was given, by its agent or each of its subagents,
-- when, at which moment, in which form, in which repository and after how
-- many of that agent's tool calls; and, as rows with no line, when kelve
-- first saw it, when one of its agents compacted, and when it was given a
-- piece of the character.
create table given (
    session text not null,
    -- The subagent, by the agent's id for it; '' for the agent itself.
    subagent text not null default '',
    line integer references lines (id) on delete cascade,
    -- The moment it was given at, from kelve's vocabulary (`core::moments`):
    -- `run/tests`; or, with no line and no form, `began` or `compacted`.
    moment text not null,
    -- How (`core::persona::Form`): `listed`, `whole` or `short` for a line;
    -- `core`, `voice` or `key/<key>` for the character.
    form text not null default '',
    at integer not null,
    root text,
    calls integer not null default 0,
    call text
) strict;
create index given_session on given (session, subagent, at);

-- What the person said their agent should have done instead, under one
-- of a session's lines, and the line it made or was found to say the same
-- as: each shown under that line of the session.
create table instead (
    session text not null,
    -- The session's line, as the log numbers it, from 1.
    seq integer not null,
    line integer not null references lines (id) on delete cascade,
    at integer not null,
    primary key (session, seq, line)
) strict;

-- The sandbox as the person arranges it (`core::tree`): folders and tasks,
-- as a tree. A task is kelve's own, by its id, or one of theirs
-- (`own_tasks`); a folder kelve made keeps its path in content/tasks/, where
-- kelve's new tasks go. Ids aren't used again, so nothing of a task deleted
-- is taken for another's.
create table sandbox (
    id integer primary key autoincrement,
    parent integer references sandbox (id) on delete cascade,
    place integer not null,
    name text not null,
    task text unique,
    builtin text unique
) strict;
create index sandbox_parent on sandbox (parent, place);

-- The person's own tasks, each its file as kelve writes it (`core::task`),
-- secrets taken out.
create table own_tasks (
    id text primary key,
    file text not null,
    at integer not null
) strict;

-- The person's flow for each task, as last typed, and the agent's own for
-- a task it wrote alone.
create table flows (
    task text not null,
    whose text not null check (whose in ('you', 'dot')),
    text text not null,
    at integer not null,
    primary key (task, whose)
) strict;

-- What kelve's model learnt from a flow of a task, as JSON
-- (`core::views::Learnt`): the parts of it kept and the lines they made,
-- and what was left out. The same flow teaches the same again.
create table learnt (
    task text not null,
    flow text not null,
    learnt text not null,
    at integer not null,
    primary key (task, flow)
) strict;

-- Try it and Compare with standard: the person's own agent run twice on a
-- situation like a task's, without kelve and with it (`server::tries`).
-- Kept by what makes a pair the same, so the same flow, lines, agent and
-- model open the pair already made.
create table tries (
    id text primary key,
    task text not null,
    -- `core::tries::key`: the task, its flow, the persona's lines, the
    -- agent and its model.
    key text not null,
    -- Try it learns from the flow first; Compare with standard doesn't.
    learn integer not null default 0,
    agent text not null default '',
    model text not null default '',
    -- The lines the run with kelve is given, by id, as JSON: the
    -- persona's as the try started.
    lines text not null default '[]',
    -- `learning`, `writing`, `running`, `done` or `failed`.
    state text not null,
    -- The try as the page shows it, as JSON (`core::views::TryView`).
    view text not null default '{}',
    started integer not null,
    ended integer
) strict;
create index tries_key on tries (key, state);
create index tries_started on tries (started);

-- The sessions of a try's runs, as kelve's hook saw them in a run's
-- folder: kept apart from the person's log, which never lists them. The
-- run without kelve's only to find its transcript; the hook says nothing
-- there.
create table try_sessions (
    session text primary key,
    try text not null,
    side text not null check (side in ('with', 'without')),
    transcript text,
    at integer not null
) strict;
create index try_sessions_try on try_sessions (try);

-- Whether the agent did what a line says, each time it was given at a
-- moment its check can see (`core::followed`), once the turn told.
create table followed (
    session text not null,
    subagent text not null default '',
    line integer not null references lines (id) on delete cascade,
    -- When it was given, as `given` keeps it.
    given_at integer not null,
    followed integer not null,
    -- The step that showed it: its tool call, where it was one, and when.
    call text,
    at integer,
    primary key (session, subagent, line, given_at)
) strict;
create index followed_line on followed (line);
