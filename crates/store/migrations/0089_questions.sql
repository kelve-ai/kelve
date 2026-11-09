-- The one-question loop (round two): each question kelve asks from a
-- skill's pile, as the person met it. When it was last shown, so one unseen
-- for two weeks drops out, and how often it was let go with Esc: twice, and
-- it drops out too (core::questions).
create table questions (
    debrief integer not null references debriefs (id) on delete cascade,
    key text not null,
    seen_at integer,
    skipped integer not null default 0,
    primary key (debrief, key)
) strict;

-- What the person corrected, as a question: the learn job asks it, as kelve
-- puts it to them, beside the rule it drew from their words.
alter table candidates add column question text not null default '';

-- One question under a part (board PartHintsAsk): asked once a part, when
-- kelve's code finds it left hanging, too short or with no example, or a
-- check found it changed nothing or wasn't followed. The agent drafts its
-- answer; the person's answer is the part's next paragraph.
create table part_questions (
    id integer primary key autoincrement,
    -- The skill, by name, and where it is: '' for the person's own.
    skill text not null,
    root text not null default '',
    -- The part's heading, normalised, and as written.
    part text not null,
    heading text not null,
    -- Why it's asked: `hanging`, `short`, `example`, `nothing` or `missed`.
    reason text not null,
    question text not null,
    draft text not null default '',
    state text not null default 'asked'
        check (state in ('asked', 'drafted', 'answered', 'dismissed')),
    -- On the question page, the debrief and key of the question its part
    -- answered: its check starts once this one is settled.
    debrief integer,
    key text,
    made_at integer not null,
    settled_at integer,
    unique (skill, root, part)
) strict;

-- What came of checks, told once at the next hand-over: when it was last
-- told.
create table told (
    what text primary key,
    at integer not null
) strict;
