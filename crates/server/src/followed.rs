//! Whether the person's agent did what each line said after it was given
//! (`core::followed`), worked out by kelve's hook as a turn is told (the
//! agent's turn ends, or the person writes again), and kept: per line for
//! the quarters ("Followed 12 of 14 times"), per session for the log
//! ("Did it your way 3 times"). Only the agent's own turns are read, not
//! its helpers'.

use kelve_core::agents::Agent;
use kelve_core::followed::{Check, judge};
use kelve_core::persona::Form;
use kelve_store::followed::{self as store, Judged};
use kelve_store::{Conn, Result, lines, persona, session_log};

/// Judges each line given in a session at its moment that hasn't been
/// judged yet, where what the agent did after now tells.
pub async fn settle(conn: &mut Conn, agent: Agent, session: &str) -> Result<()> {
    let gave: Vec<_> = persona::given_to(conn, session)
        .await?
        .into_iter()
        .filter(|g| g.line != kelve_core::persona::CHARACTER && g.subagent.is_empty())
        .filter(|g| {
            matches!(
                Form::parse(&g.form),
                Some(Form::Whole | Form::Short | Form::Refused)
            )
        })
        .collect();
    if gave.is_empty() {
        return Ok(());
    }
    let done = store::judged_in(conn, session).await?;
    let events = session_log::events(conn, session).await?;
    for g in gave {
        if done
            .iter()
            .any(|(line, sub, at)| *line == g.line && sub.is_empty() && *at == g.at)
        {
            continue;
        }
        let Some(check) = lines::one(conn, g.line).await?.as_ref().and_then(Check::of) else {
            continue;
        };
        // After the step it was given at: the tool call it came with, or
        // what had happened when it was given.
        let at = g
            .call
            .as_deref()
            .and_then(|c| events.iter().position(|e| e.call.as_deref() == Some(c)))
            .or_else(|| events.iter().rposition(|e| e.at.is_some_and(|t| t <= g.at)));
        let after = at.map_or(&events[..], |i| &events[i + 1..]);
        let Some(found) = judge(check, Some(agent), after) else {
            continue;
        };
        let step = &after[found.at];
        store::keep(
            conn,
            &Judged {
                session,
                subagent: "",
                line: g.line,
                given_at: g.at,
                followed: found.followed,
                call: step.call.as_deref(),
                at: step.at,
            },
        )
        .await?;
    }
    Ok(())
}
