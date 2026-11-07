-- Each session's last moment, by kind, and the agent whose hook saw it: so
-- home says whether the agent is working from what happened (a prompt or a
-- tool moment, then its turn ending), not from how lately it called kelve.
-- `prompt_at` is when the person last wrote in the session, for the clock.
alter table moments add column what text not null default '';
alter table moments add column agent text not null default '';
alter table moments add column prompt_at integer;
