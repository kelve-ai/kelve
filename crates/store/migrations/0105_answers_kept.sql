-- From the person's answers to the rules of their persona (docs/persona.md,
-- `server::expand`): each answer or correction kept as given, the rules it
-- made or strengthened, and how each rule is found and grouped.

-- The group kelve put a rule under, named as a way of thinking: '' until
-- it's grouped. When the agent is given it, as a plain sentence for the
-- person. Whose words the rule is. How far kelve's model has got with it:
-- `done`, `waiting`, or `plain` (kept in the person's own words, as what it
-- wrote didn't pass the guard). The decision in the log it came from.
alter table persona_records add column "group" text not null default '';
alter table persona_records add column given_when text not null default '';
alter table persona_records add column whose text not null default 'kelve'
    check (whose in ('person', 'kelve'));
alter table persona_records add column expansion text not null default 'done'
    check (expansion in ('done', 'waiting', 'plain'));
alter table persona_records add column decision integer;

-- Where each record was given: the repository the agent worked in.
alter table persona_given add column root text;

-- The person's answers, corrections and own lines, as given: what each was
-- about (`core::expand::Work`, as JSON), and what came of it.
create table persona_inputs (
    id integer primary key,
    persona integer not null references personas (id) on delete cascade,
    said text not null,
    work text not null default '{}',
    handover integer,
    decision integer,
    -- For a rule the person wrote or changed: that rule, whose finding is
    -- written again from their words.
    rule integer references persona_records (id) on delete cascade,
    -- `waiting` for kelve's model, `kept` as rules, or `plain`: kept in
    -- their own words.
    state text not null default 'waiting' check (state in ('waiting', 'kept', 'plain')),
    -- What it was brought over from (a part of a skill), so each is brought
    -- once.
    brought text unique,
    made integer not null,
    done integer
) strict;
create index persona_inputs_state on persona_inputs (state);

-- Which inputs each rule rests on: those that made it, strengthened it, or
-- changed its words.
create table persona_rests (
    record integer not null references persona_records (id) on delete cascade,
    input integer not null references persona_inputs (id) on delete cascade,
    primary key (record, input)
) strict;
create index persona_rests_input on persona_rests (input);
