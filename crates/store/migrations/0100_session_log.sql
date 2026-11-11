-- What kelve's hook saw in each of the person's agent's sessions, in order:
-- the person's messages, each tool call (its input clipped, secrets
-- stripped) and how it ended, the agent's last message as its turn ended,
-- and its compactions. Read with the agent's own transcript at hand-over, to
-- find what the agent decided. Kept a month.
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
    primary key (session, seq)
) strict;
create index session_events_at on session_events (at);

-- Where each session's agent keeps its own transcript, as its hook said.
create table session_transcripts (
    session text primary key,
    agent text not null default '',
    path text not null,
    -- When kelve last read it to, in milliseconds: the latest event it
    -- took from it.
    read_to integer,
    -- When the hook last named it.
    at integer not null
) strict;
create index session_transcripts_at on session_transcripts (at);
