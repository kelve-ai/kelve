-- The paths that grow with use, read by what they point at: a debrief's
-- past task, a handover's, the evidence of a handover or a repository, a
-- session's handovers, a repository's debriefs in a session, and the checks
-- of a past task.
create index past_tasks_debrief on past_tasks (debrief);
create index past_tasks_handover on past_tasks (handover);
create index evidence_handover on evidence (handover);
create index evidence_root on evidence (root, at);
create index handovers_session on handovers (session, at);
create index debriefs_session_root on debriefs (session, root, state);
create index checks_task on checks (task);
