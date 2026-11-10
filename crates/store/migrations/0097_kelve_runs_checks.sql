-- kelve starts a check's runs itself now, each inside the person's agent's
-- own sandbox, with their yes at setup (docs/skills.md, "Each part is
-- checked"). How far a check has got is kept on the check, as kelve starts
-- and ends each run, and when it last did either, not on an agent's job.
alter table checks add column runs_started integer not null default 0;
alter table checks add column runs_done integer not null default 0;
alter table checks add column started_at integer;
alter table checks add column heard_at integer;

-- The `compare` and `judge` jobs are no longer the agent's: any still open
-- are dropped, and their checks run again from the start, by kelve.
update asks set state = 'dropped', taken_at = null
 where kind in ('compare', 'judge') and state in ('waiting', 'taken');
