-- Teaching a skill a choice at a time: where the person's sheet goes in the
-- skill, its section and its part's heading, and what came of each choice:
-- added to a skill, with the edit that undoes it, or put off for the day.
alter table notebook add column section text not null default '';
alter table notebook add column heading text not null default '';

create table taught_choices (
    debrief integer not null references debriefs (id) on delete cascade,
    key text not null,
    skill text not null,
    how text not null check (how in ('added', 'later')),
    edit integer,
    at integer not null,
    -- The person's day, as YYYY-MM-DD.
    day text not null,
    primary key (debrief, key)
) strict;
create index taught_choices_at on taught_choices (at);
