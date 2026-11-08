-- What the old list of work and opening folders left behind: which files
-- of a folder an agent opened, and the idea a job was for. Nothing reads or
-- writes either now.
alter table opened drop column only;
alter table asks drop column idea;
