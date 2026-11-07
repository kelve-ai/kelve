-- Each handover of a piece of work is covered by that work's debrief. Those
-- from before this said nothing, so an earlier one looked like small work with
-- no debrief, and asking for one took the debrief back to it.
update handovers set debrief = (
    select d.id from debriefs d join handovers later on later.id = d.handover
     where later.opened = handovers.opened and later.id >= handovers.id
     order by later.id limit 1
)
where debrief is null and opened is not null and exists (
    select 1 from debriefs d join handovers later on later.id = d.handover
     where later.opened = handovers.opened and later.id >= handovers.id
);
