-- A debrief no longer asks for work to be redone: wanting it changed is for
-- telling your agent. Jobs kept for it go, with what kept track of them.
delete from asks where kind = 'redo';
drop table redos_told;
alter table teachings drop column redo;
