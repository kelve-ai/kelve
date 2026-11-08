-- The day's sitting (core::sitting): each choice waiting in a debrief, by
-- what it's taught under there, with the day it was first offered, when the
-- person went past it in a sitting, and the day it came back, once.
create table sitting_choices (
    debrief integer not null references debriefs (id) on delete cascade,
    key text not null,
    -- The person's day, as YYYY-MM-DD.
    first_day text not null,
    reached_at integer,
    reached_day text,
    back_day text,
    primary key (debrief, key)
) strict;

-- Each day's sitting the person ended, and the debriefs it sent, as JSON.
create table sittings (
    day text primary key,
    ended_at integer not null,
    sent text not null default '[]'
) strict;
