-- Where a decision log starts and ends, so nothing the agent did goes into
-- two logs. For each session and each folder handed over, how far its
-- events have been taken into a log; for each hand-over, the stretch of
-- each session it took. A hand-over takes what hasn't been taken, up to
-- itself, and marks it taken: handing over again takes only what's new.

-- Where the agent was working as each event happened, as its hook said,
-- to tell work in this folder from work in another; and, for an event in
-- one of its subagents, that subagent's id as the agent names it. Rows
-- logged before this have neither.
alter table session_events add column cwd text;
alter table session_events add column subagent text;

-- How far each session's events in a folder have been taken into a log:
-- every event before `taken_to` (ms) has been.
create table session_taken (
    session text not null,
    root text not null,
    taken_to integer not null,
    primary key (session, root)
) strict;

-- The stretch of a session a hand-over took into its log, as its log was
-- first found: events from `from_at` up to, not including, `to_at`. A
-- hand-over that took nothing keeps one row with no session, so it isn't
-- taken again.
create table log_windows (
    handover integer not null references handovers (id) on delete cascade,
    debrief integer not null,
    session text not null,
    root text not null,
    from_at integer not null,
    to_at integer not null,
    primary key (handover, session)
) strict;
create index log_windows_debrief on log_windows (debrief);

-- Whether a log takes its events by these windows: every log made from now
-- on. A log made before doesn't, and a hand-over of the same work starts a
-- log of its own instead of joining it.
alter table debriefs add column windowed integer not null default 0;

-- A decision made by one of the agent's subagents: the subagent's
-- description, in a few words; and, for each decision, what it did, a few
-- plain steps built in code from the events it cites, as JSON
-- (`[{ "what": "Ran `cargo test`", "failed": false }]`).
alter table decisions add column by_agent text;
alter table decisions add column did text not null default '[]';

-- A stage of a subagent's work: whose.
alter table decision_stages add column by_agent text;

-- What each of kelve's own model's jobs cost, in tokens, every call it took
-- counted: what a piece of work's log took is the sum of its jobs'.
alter table asks add column tokens_in integer not null default 0;
alter table asks add column tokens_out integer not null default 0;
