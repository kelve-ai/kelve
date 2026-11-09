-- Who took a job, by its session where it says, else its name: what kelve's
-- jobs session took shows as its own.
alter table asks add column taken_by text;

-- A job an agent set aside, as one it couldn't do properly: it waits again,
-- but not for the session that set it aside, for a while; and why, for the
-- agent that takes it next.
alter table asks add column aside_by text;
alter table asks add column aside_at integer;
alter table asks add column aside_why text;
