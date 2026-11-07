-- How far the person has gone through a debrief, one thing at a time: where
-- it opens again. What they answered is kept by its title, so a rewrite starts
-- this from nothing and they go on from the first thing still unanswered.
alter table debriefs add column reached integer not null default 0;
