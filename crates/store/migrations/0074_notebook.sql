-- What the person thinks as they go through a debrief: one markdown document
-- for each choice, by its title, so it outlives the debrief being rewritten.
-- It's theirs alone: no job's material holds it, and nothing sends it anywhere.
create table notebook (
    debrief integer not null references debriefs (id) on delete cascade,
    key text not null,
    title text not null,
    markdown text not null default '',
    updated_at integer not null,
    primary key (debrief, key)
) strict;
create index notebook_updated on notebook (updated_at);
