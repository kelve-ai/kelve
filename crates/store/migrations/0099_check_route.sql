-- How a check's run with the part was given it: `hook`, by kelve's hook at
-- the moments it gives the person's skills, as their own sessions get them;
-- or `folder`, as a skill of its own in the agent's project skills folder
-- (or a section of AGENTS.md), which the agent loads itself. Fixed by the
-- first run its check prepared, so a check never mixes them. Null for a
-- run prepared before kelve chose: those were all `folder`.
alter table checks add column route text;
