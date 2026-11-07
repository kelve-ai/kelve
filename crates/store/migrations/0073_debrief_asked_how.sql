-- The person asked what else their agent chose, when a debrief had nothing to
-- teach: its next writing says, and it's asked once.
alter table debriefs add column asked_how integer not null default 0;
