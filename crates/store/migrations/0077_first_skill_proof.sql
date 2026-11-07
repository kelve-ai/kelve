-- The first skill's proof, measured rather than counted
-- (research/benchmarks-and-loop.md, §3.1): a verified score as the app last
-- saw it, so home reads it without asking kelve.ai, and the kind of work each
-- blind pick was on, so picks count towards the kind they're about.
alter table hosted_runs add column score_view text;
alter table fits_picks add column kind text;
