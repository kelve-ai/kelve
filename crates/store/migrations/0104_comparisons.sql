-- Comparing (persona-loop-design.md, section 6): one past task redone by the
-- person's agent three ways, twice each, with nothing, with their persona,
-- and with a stand-in's records; each run read as a decision log; their
-- decisions paired by what they're about; and the person's blind picks.
-- Private: nothing here leaves the person's computer.

create table comparisons (
    id integer primary key,
    task integer not null references past_tasks (id) on delete cascade,
    -- The person's persona compared, and the records of it its runs are
    -- given, by id, as JSON: taken as the comparison starts, so a run
    -- never reads the live persona.
    persona integer not null references personas (id) on delete cascade,
    records text not null default '[]',
    -- The stand-in made for it: a persona of kind `placebo`, never given
    -- outside a comparison.
    placebo integer references personas (id) on delete set null,
    -- The agent its runs are of, and the model they're told, when kelve
    -- tells them one.
    agent text not null,
    model text,
    -- `making` the stand-in, `running`, `reading` each run's log,
    -- `pairing`, `ready` for picks, `finished`, or `failed`, with why.
    state text not null default 'making'
        check (state in ('making', 'running', 'reading', 'pairing', 'ready', 'finished', 'failed')),
    said text,
    -- For each pair of arms, whether Run 1 is the persona's, chosen at
    -- random and kept; and when the person finished picking there.
    nothing_first integer not null,
    stand_in_first integer not null,
    nothing_done integer,
    stand_in_done integer,
    made integer not null
) strict;
create index comparisons_task on comparisons (task);

-- Each run, inserted in an order chosen at random, so nothing in its id
-- says what it was given. Its folder's name; how it went (`waiting`,
-- `running`, `done`, `failed`, and why a failed one doesn't count); what
-- it took; the records the hook gave it, as JSON; its trace and its change,
-- read as it ended, its folder gone; and its decision log, settled, with
-- the log's facts.
create table comparison_runs (
    id integer primary key,
    comparison integer not null references comparisons (id) on delete cascade,
    arm text not null check (arm in ('none', 'persona', 'placebo')),
    repeat integer not null,
    run text not null,
    state text not null default 'waiting'
        check (state in ('waiting', 'running', 'done', 'failed')),
    said text,
    tokens integer,
    turns integer,
    model text,
    given text not null default '[]',
    trace text,
    change text,
    log text,
    facts text,
    ended integer
) strict;
create index comparison_runs_comparison on comparison_runs (comparison);

-- What the runs decided, paired for one pair of arms (`nothing` or
-- `stand-in`), in order: what it's about; `same`, `different`, `only_one`
-- or `varies`; the decision shown for each side, by its run and its number
-- in that run's log; and the record the persona's side followed, when its
-- log says it followed one.
create table comparison_pairs (
    id integer primary key,
    comparison integer not null references comparisons (id) on delete cascade,
    against text not null check (against in ('nothing', 'stand-in')),
    place integer not null,
    about text not null,
    state text not null check (state in ('same', 'different', 'only_one', 'varies')),
    persona_run integer references comparison_runs (id) on delete set null,
    persona_decision integer,
    other_run integer references comparison_runs (id) on delete set null,
    other_decision integer,
    record integer references persona_records (id) on delete set null
) strict;
create index comparison_pairs_comparison on comparison_pairs (comparison, against, place);

-- The person's pick at a difference, made blind: the persona's side, the
-- other, or the same to them. A pick for the other side is kept against
-- the record that caused the difference.
create table comparison_picks (
    pair integer primary key references comparison_pairs (id) on delete cascade,
    picked text not null check (picked in ('persona', 'other', 'same')),
    record integer references persona_records (id) on delete set null,
    at integer not null
) strict;
create index comparison_picks_record on comparison_picks (record, picked);
