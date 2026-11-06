-- What the person is teaching their agent from a debrief, in their own words
-- (docs/skills.md): from a choice in how it went about the work, a part of
-- their skills it didn't follow, or something they corrected. Kept as they
-- write it, so a draft keeps itself, and marked taught when they say so.
create table teachings (
    debrief integer not null references debriefs (id) on delete cascade,
    -- What it's on: `approach:<title>`, `used:<skill>:<part>` or
    -- `caught:<candidate>`.
    key text not null,
    words text not null default '',
    taught integer not null default 0,
    -- And redo this work that way too.
    redo integer not null default 0,
    -- The skill they chose by its name, `new` for a new one, or '' for the
    -- one kelve would pick.
    target text not null default '',
    -- The part it became, once it's placed, to take it back.
    candidate integer references candidates (id) on delete set null,
    updated_at integer not null,
    primary key (debrief, key)
) strict;
