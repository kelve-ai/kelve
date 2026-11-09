-- How far the agent says a job has got: a check redoes a past task in runs,
-- and says as each starts and finishes, so the skills page shows what's
-- really happening. When the agent last said anything of a job: one taken
-- and let go after that went quiet, and the page says so.
alter table asks add column runs_started integer not null default 0;
alter table asks add column runs_done integer not null default 0;
alter table asks add column heard_at integer;

-- Fits you is gone (Nathan, 9 November): what it kept for the agent to redo
-- is taken off its list.
update asks set state = 'dropped', taken_off_at = cast(unixepoch('subsec') * 1000 as integer), taken_at = null
 where key like 'compare:fits:%' and state in ('waiting', 'taken');
