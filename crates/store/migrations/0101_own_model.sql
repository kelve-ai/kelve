-- kelve's own model, on the person's key (server::model). The key itself is
-- kept sealed in `secrets`, as `keys.model.<provider>`.

-- What each call to it cost, for Settings and the daily limit: tokens in
-- (those read from the provider's cache among them) and out, by job kind.
create table model_usage (
  id integer primary key,
  at integer not null,
  kind text not null,
  provider text not null,
  model text not null,
  tokens_in integer not null,
  tokens_out integer not null,
  cached_in integer not null default 0
);
create index model_usage_at on model_usage (at);

-- The kinds of job kelve's own model does, never the person's agent: kept
-- from `server::model::OWN` as kelve starts, so every query of what waits
-- for the agent can leave them out.
create table own_kinds (kind text primary key);
