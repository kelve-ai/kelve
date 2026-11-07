-- What held: each part of the person's skills their agent followed, or
-- didn't, in a piece of real work, as its debrief said
-- (research/benchmarks-and-loop.md, §3.6). Free evidence, and the loop's
-- true reward: "it did what you taught it".
create table part_held (
    part integer not null references parts (id) on delete cascade,
    debrief integer not null references debriefs (id) on delete cascade,
    followed integer not null check (followed in (0, 1)),
    -- What showed it, in a line.
    how text not null default '',
    at integer not null,
    primary key (part, debrief)
) strict;
create index part_held_at on part_held (at);
