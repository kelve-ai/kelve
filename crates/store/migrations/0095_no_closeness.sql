-- How close each run of a check came to what the person kept went with
-- the closeness gate (research/checks-design-round-two.md): nothing reads it.
alter table checks drop column with_close;
alter table checks drop column without_close;
