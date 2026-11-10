-- `?` research on the question page (round two): a line in an answer that
-- starts with `?` is a question for the person's agent, and what it finds
-- lands faint under it. Research is asked where the answer is written: on a
-- question kelve asked, by its debrief and key, or on the one question under
-- a part, by that question's id. What it's about, its lines and what the
-- person had written are kept as they were when they asked, so the agent
-- reads the same whatever's answered since. Research on a decision, from the
-- old debrief page, stays as it was.
create table research_new (
    id integer primary key autoincrement,
    decision integer references decisions (id) on delete cascade,
    debrief integer references debriefs (id) on delete cascade,
    key text,
    part integer references part_questions (id) on delete cascade,
    state text not null default 'waiting'
        check (state in ('waiting', 'running', 'ready', 'failed')),
    question text not null,
    answer text,
    asked_at integer not null,
    answered_at integer,
    placed_at integer,
    about text not null default '',
    lines text not null default '',
    written text not null default ''
) strict;
insert into research_new (id, decision, state, question, answer, asked_at, answered_at, placed_at)
    select id, decision, state, question, answer, asked_at, answered_at, placed_at from research;
drop table research;
alter table research_new rename to research;
create index research_decision on research (decision);
create index research_question on research (debrief, key);
create index research_part on research (part);
