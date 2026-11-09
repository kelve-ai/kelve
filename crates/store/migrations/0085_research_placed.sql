-- Research lands in the person's page as markdown they can keep, change or
-- delete: when it was put there, so text they deleted doesn't come back.
alter table research add column placed_at integer;
