-- Decisions found by kelve's own model (persona-loop-design.md, sections 2
-- and 3): from the trace of a hand-over, a request at a time, with the
-- agent's own account beside it, checked in code. A debrief whose decisions
-- are found this way keeps no markdown: it's a decision log.

-- Whether its decisions are found by kelve's model, as a log, rather than
-- written by the agent as a debrief; and, once found, the log's own facts
-- as JSON: its requests, what the agent said that the trace doesn't bear
-- out about no one decision, its tool calls, how long it took, and whether
-- there was a trace.
alter table debriefs add column found integer not null default 0;
alter table debriefs add column log text;

-- Each decision, as found: what else was open, why and where that comes
-- from (`trace`, `account` or `none`; '' for one the agent wrote in a
-- debrief), the events that quote it, what it was about (approach,
-- dependency, scope, assumption, check, against; `kind` already holds the
-- kind of work its lines are), the events that show it, what it had seen,
-- the earlier decision it rests on by number, what followed from it (its
-- lines stay in `lines`), whether its account and the trace agree
-- (`agree`, `account_only`, `trace_only`, `contradicted`), what it said
-- that the trace doesn't bear out, and the record it followed. Its request
-- and its first event place it on the timeline. Event lists are JSON.
alter table decisions add column over text not null default '[]';
alter table decisions add column why text not null default '';
alter table decisions add column why_source text not null default '';
alter table decisions add column why_events text not null default '[]';
alter table decisions add column decision_kind text not null default '';
alter table decisions add column events text not null default '[]';
alter table decisions add column seen text not null default '[]';
alter table decisions add column after integer;
alter table decisions add column followed text not null default '[]';
alter table decisions add column checked text not null default '';
alter table decisions add column mismatches text not null default '[]';
alter table decisions add column from_record integer;
alter table decisions add column segment integer;
alter table decisions add column place integer;
-- The question kelve's model wrote about it, from the finished log, kept in
-- `question` as the debrief's are: why it's worth asking, and its place
-- among the log's questions. Shown and let go as the one-question loop's
-- are, in `questions`, under the key `log:<decision id>`.
alter table decisions add column question_worth text not null default '';
alter table decisions add column question_rank integer;

-- What the agent did between decisions: for each of the person's requests,
-- stages of one kind of doing, each with the events it covers and its tool
-- calls and failures, counted from the trace.
create table decision_stages (
    id integer primary key autoincrement,
    debrief integer not null references debriefs (id) on delete cascade,
    -- The request it's in, by its place in the trace, and its own place.
    segment integer not null,
    number integer not null,
    kind text not null
        check (kind in ('looked', 'searched', 'tried', 'failed', 'changed', 'checked')),
    summary text not null,
    from_event integer not null,
    to_event integer not null,
    calls integer not null default 0,
    failed integer not null default 0
) strict;
create index decision_stages_debrief on decision_stages (debrief);

-- The person's answers about decisions on the log: a correction in their
-- own words, or an answer to a question kelve asked about one, kept as
-- given. Each waits until what turns answers into what the agent is given
-- takes it.
create table decision_answers (
    id integer primary key autoincrement,
    decision integer not null references decisions (id) on delete cascade,
    -- The question it answers; null for a correction.
    question text,
    answer text not null,
    at integer not null,
    taken_at integer
) strict;
create index decision_answers_waiting on decision_answers (taken_at, at);
create index decision_answers_decision on decision_answers (decision);
