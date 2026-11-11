-- Checks on the persona's rules, and what came of them (docs/persona.md):
-- a rule's check, tested before a tool call and after it; whether it held
-- or was broken after each tool call it was about; and what each session
-- was given, by tool call, so a "don't" can be given again a long way on
-- and a rule made while a session is open reaches it.

-- A rule's check, as JSON (`core::persona::Check`): null for none. Times it
-- held, times it was broken, and of those, times after the session had
-- been given it twice. When it was last broken or said again.
alter table persona_records add column "check" text;
alter table persona_records add column held integer not null default 0;
alter table persona_records add column broken integer not null default 0;
alter table persona_records add column ignored integer not null default 0;
alter table persona_records add column troubled integer;

-- How many tool calls the session had made when it was given a record, and
-- the call it was given at. A row with no record and moment `began` marks
-- when kelve first saw the session.
alter table persona_given add column calls integer not null default 0;
alter table persona_given add column call text;

-- What came of each tool call for each rule it was about: held, or broken.
-- Never what was written or run: only the call's id, as the agent names
-- it, to find the decision it was part of.
create table persona_outcomes (
    session text not null,
    record integer not null references persona_records (id) on delete cascade,
    call text,
    held integer not null,
    at integer not null
) strict;
create index persona_outcomes_session on persona_outcomes (session, at);
create index persona_outcomes_record on persona_outcomes (record);

-- A comparison's run: the tool calls after which a rule it was given held,
-- with the rule, as JSON, from what kelve's hook kept in the run's folder.
alter table comparison_runs add column held text not null default '[]';
