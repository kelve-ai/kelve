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
-- wait.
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
    created_at integer not null default (cast(unixepoch('subsec') * 1000 as integer))
) strict;
create index jobs_ready on jobs (run_at) where locked_at is null;

-- The agents that have called kelve, with the model and plan each said it
-- runs on.
create table agents (
    name text primary key,
    model text,
    plan text,
    first_seen_at integer not null,
    last_seen_at integer not null
) strict;

-- What an agent that can't be given text at the moment gets at its next
-- call. Kept a day.
create table held_for_agent (
    id integer primary key,
    session text not null,
    text text not null,
    at integer not null
) strict;
create index held_for_agent_session on held_for_agent (session);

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

-- The person's persona: their records, each given through kelve's hook at
-- the moments it applies.
create table persona_records (
    id integer primary key,
    -- The person's own words, as they gave them. Never changed.
    said text not null,
    -- One sentence: what to do, when, and the exception.
    rule text not null,
    why text not null default '',
    example text not null default '',
    -- Where it applies, as JSON (`core::persona::Scope`).
    scope text not null default '{"kind":"everywhere"}',
    -- For finding it as the agent works, as JSON: file patterns, a tool and
    -- a command pattern.
    triggers text not null default '{}',
    -- Plain sentences of when it comes up, as a JSON list.
    situations text not null default '[]',
    -- `active`, `superseded` or `retired`. A record is never overwritten.
    state text not null default 'active'
        check (state in ('active', 'superseded', 'retired')),
    superseded_by integer references persona_records (id),
    state_at integer,
    -- Times it was sent, and when it was last sent.
    sent integer not null default 0,
    last_sent integer,
    made integer not null
) strict;
create index persona_records_state on persona_records (state);

-- Finding records by the words of what the person asks.
create virtual table persona_text using fts5 (
    rule, situations, why,
    content = 'persona_records', content_rowid = 'id',
    tokenize = 'porter unicode61'
);

create trigger persona_text_in after insert on persona_records begin
    insert into persona_text (rowid, rule, situations, why)
    values (new.id, new.rule, new.situations, new.why);
end;

create trigger persona_text_out after delete on persona_records begin
    insert into persona_text (persona_text, rowid, rule, situations, why)
    values ('delete', old.id, old.rule, old.situations, old.why);
end;

create trigger persona_text_changed after update of rule, situations, why on persona_records begin
    insert into persona_text (persona_text, rowid, rule, situations, why)
    values ('delete', old.id, old.rule, old.situations, old.why);
    insert into persona_text (rowid, rule, situations, why)
    values (new.id, new.rule, new.situations, new.why);
end;

-- What each session was given, when, how, in which repository and after
-- how many of its tool calls; and when kelve first saw it, and when it
-- compacted, as rows with no record.
create table persona_given (
    session text not null,
    record integer references persona_records (id) on delete cascade,
    moment text not null,
    at integer not null,
    root text,
    calls integer not null default 0,
    call text
) strict;
create index persona_given_session on persona_given (session, at);
