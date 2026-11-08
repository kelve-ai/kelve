-- What each debrief covered (core::covered): the commits it was of, by id;
-- each file's patch in them, by its patch id; and, file by file, the keys of
-- the lines they added and took out. A handover is then only what no
-- debrief has covered, in the same repository, from any of its worktrees.
create table debriefed (
    debrief integer not null references debriefs (id) on delete cascade,
    -- The repository, as all its worktrees share it: its git folder.
    repo text not null,
    kind text not null check (kind in ('commit', 'patch', 'lines')),
    -- A commit's id, a patch id, or, for `lines`, a file's path.
    key text not null,
    -- For `lines`: the keys of the lines added and taken out, as JSON.
    lines text,
    primary key (debrief, kind, key)
) strict;
create index debriefed_repo on debriefed (repo, kind);

-- The repository a handover is in, as all its worktrees share it: work on
-- one branch of it, from any session, rolls up into one debrief.
alter table handovers add column repo text not null default '';

-- How much of each file handed over is new: none of it (`seen`), or, when
-- only some is, its new hunks and their counts. Null when all of it is.
alter table handover_files add column seen integer not null default 0;
alter table handover_files add column new_hunks text;
alter table handover_files add column new_added integer;
alter table handover_files add column new_removed integer;

-- A debrief of what's new since the person read another of the same work,
-- shown as "Since you read it".
alter table debriefs add column follows integer references debriefs (id) on delete set null;

-- Each choice as it can be ranked and gathered across debriefs: its
-- question, the kind of work its lines are, and how many lines it's about.
alter table decisions add column question text not null default '';
alter table decisions add column kind text not null default '';
alter table decisions add column size integer not null default 0;
