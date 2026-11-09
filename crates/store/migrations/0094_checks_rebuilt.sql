-- Checks, rebuilt to measure properly in any agent
-- (research/checks-design-round-two.md). A part's check is a batch: a screen
-- on the task it was taught from (one run without it), then pairs on
-- held-out relevant tasks, one at a time, until the verdict is clear. kelve
-- prepares each run in its own folder; the jobs session starts it headless;
-- kelve reads its change and transcript itself. What a pair shows is kept
-- here; what a batch decided, in `check_verdicts`.
create table checks_new (
    id integer primary key autoincrement,
    part integer not null references parts (id) on delete cascade,
    task integer not null references past_tasks (id) on delete cascade,
    state text not null default 'waiting'
        check (state in ('waiting', 'running', 'judging', 'done', 'failed', 'stopped')),
    -- What it showed: `win`, `loss`, `same` or `skip` for a pair, `did` or
    -- `didnt` for a screen. From before: `works`, `no_difference` or `failed`.
    verdict text,
    notes text,
    wording text,
    asked_at integer not null,
    done_at integer,
    batch integer not null default 0,
    with_close real,
    without_close real,
    kind text not null default 'pair' check (kind in ('pair', 'first', 'screen')),
    -- The static screen: the code at the task's start already does it.
    already integer,
    -- The agent that ran it, as it named itself to `kelve check prepare`.
    agent text,
    -- Each run's name, its folder's: nothing in it says which had the part.
    with_run text,
    without_run text,
    with_followed integer,
    without_followed integer,
    with_broke integer,
    without_broke integer,
    with_tokens integer,
    without_tokens integer,
    with_loaded integer,
    without_loaded integer,
    -- Each run's change, secrets masked, for the blind judge.
    with_diff text,
    without_diff text,
    -- The blind judge, both ways round: what it answered with the part's
    -- run as A, then as B.
    judge_first text,
    judge_second text
) strict;
insert into checks_new (id, part, task, state, verdict, notes, wording, asked_at, done_at,
                        batch, with_close, without_close, kind)
    select id, part, task, state, verdict, notes, wording, asked_at, done_at,
           batch, with_close, without_close, kind
      from checks;
drop table checks;
alter table checks_new rename to checks;
create index checks_part on checks (part, state);
create index checks_task on checks (task);
create index checks_batch on checks (batch);

-- What each of a part's checks decided, in the six verdicts, at the text it
-- was checked at: two that changed nothing, and the part isn't sent to the
-- agent till it's rewritten.
create table check_verdicts (
    id integer primary key autoincrement,
    part integer not null references parts (id) on delete cascade,
    batch integer not null,
    body_hash text not null,
    verdict text not null check (verdict in ('changes', 'already_does', 'not_taken_up',
                                             'no_clear_change', 'not_enough', 'worse')),
    line text not null,
    used text,
    partial text,
    -- The relevant past tasks there were: Not enough yet tries again when
    -- there are more.
    tasks integer not null default 0,
    at integer not null
) strict;
create index check_verdicts_part on check_verdicts (part, at);

-- A part's signal: what kelve looks for in code, as the agent proposed it
-- for the text it was proposed for. `{}` when nothing in code can show it.
alter table parts add column signal text;
alter table parts add column signal_for text;

-- The batch a part's check is in now: a step for an older one is let go,
-- and one paused for this week's runs picks up from here.
alter table parts add column batch integer;
