-- A check's runs are told which model to use, the same in both runs of a
-- pair and for its judge (docs/skills.md, "Each part is checked"): the check
-- keeps it, by its ID, or nothing for the model the agent uses itself. And a
-- verdict keeps what it was checked with, to say so quietly beside it, and
-- the model by its ID, since a part holds on the model it was checked with.
alter table checks add column model text;
-- And the model its runs said they used, as their agent reports it, when
-- it does: what a check told no model ran on.
alter table checks add column reported text;
alter table check_verdicts add column checked_with text;
alter table check_verdicts add column model text;

-- A check asked for on a model of its own, as the way to a verified score
-- asks for one on the model the score will use: kept on the part while its
-- check goes, by the model's ID. Nothing for the model Settings names.
alter table parts add column check_model text;
