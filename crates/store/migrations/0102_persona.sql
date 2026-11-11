-- The person's personas: what's kept of their answers, one record for each
-- decision they made, given to their agent by kelve's hook at the moments
-- each applies (docs/persona.md). Private: never written to a file, never
-- sent to the shared graph.
create table personas (
    id integer primary key,
    name text not null,
    -- `work`, `fun` or `placebo`: someone else's, of the same length, for
    -- comparing. A placebo is never given in the person's own sessions.
    kind text not null check (kind in ('work', 'fun', 'placebo')),
    -- Whether the hook gives it: then it gives records, not skills.
    "on" integer not null default 1,
    made integer not null
) strict;

create table persona_records (
    id integer primary key,
    persona integer not null references personas (id) on delete cascade,
    -- The person's answer, as they gave it. Never changed.
    said text not null,
    -- What it was about, as JSON: the question, what the agent did, a few
    -- lines of the change.
    about text not null default '{}',
    -- One sentence: what to do, when, and the exception.
    rule text not null,
    why text not null default '',
    example text not null default '',
    -- Where it applies, as JSON (`core::persona::Scope`).
    scope text not null default '{"kind":"everywhere"}',
    -- For finding it as the agent works, as JSON: file patterns, a tool and
    -- a command pattern.
    triggers text not null default '{}',
    -- Plain sentences of when it comes up, as a JSON list.
    situations text not null default '[]',
    -- `active`, `superseded` or `retired`. A record is never overwritten:
    -- one reworded is superseded by the new one.
    state text not null default 'active'
        check (state in ('active', 'superseded', 'retired')),
    superseded_by integer references persona_records (id),
    state_at integer,
    -- The work handed over it was an answer about, when it was.
    handover integer,
    -- Times it was sent, times the person had to say it again after it
    -- was, and when it was last sent.
    sent integer not null default 0,
    said_again integer not null default 0,
    last_sent integer,
    made integer not null
) strict;
create index persona_records_persona on persona_records (persona, state);

-- Each record's rule, situations and reason, for finding it in what the
-- person asks.
create virtual table persona_text using fts5 (
    rule, situations, why,
    content = 'persona_records', content_rowid = 'id',
    tokenize = 'porter unicode61'
);
create trigger persona_text_in after insert on persona_records begin
    insert into persona_text (rowid, rule, situations, why)
    values (new.id, new.rule, new.situations, new.why);
end;
create trigger persona_text_out after delete on persona_records begin
    insert into persona_text (persona_text, rowid, rule, situations, why)
    values ('delete', old.id, old.rule, old.situations, old.why);
end;
create trigger persona_text_changed after update of rule, situations, why on persona_records begin
    insert into persona_text (persona_text, rowid, rule, situations, why)
    values ('delete', old.id, old.rule, old.situations, old.why);
    insert into persona_text (rowid, rule, situations, why)
    values (new.id, new.rule, new.situations, new.why);
end;

-- What each session was given, and when: a record as one line (`start`,
-- `compacted`) or whole (`prompt`, `tool`). A compaction with no record
-- marks where what was given before is forgotten.
create table persona_given (
    session text not null,
    record integer references persona_records (id) on delete cascade,
    moment text not null,
    at integer not null
) strict;
create index persona_given_session on persona_given (session, at);
