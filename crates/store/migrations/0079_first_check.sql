-- A part's first check runs on the work it was taught from, with the part
-- alone: the debrief's own choice is what the agent did without it
-- (research/benchmarks-and-loop.md, §3.7). `pair` is a check as before, one
-- run each way.
alter table checks add column kind text not null default 'pair' check (kind in ('pair', 'first'));
