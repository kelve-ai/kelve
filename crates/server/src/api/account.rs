//! The person's kelve account. Signing in happens in their browser, so
//! there's nothing to type here: kelve says "Continue in your browser"
//! for a moment, and then they're signed in. The shared API that will hold
//! accounts isn't there yet, so for now this stands in for it, finishing
//! by itself after a moment, as the browser would.

use std::time::Duration;

use axum::Json;
use axum::extract::State;
use kelve_core::views::{Account, ServerEvent};

use crate::auth::Me;
use crate::error::ApiResult;
use crate::state::Shared;

/// How long the stand-in's browser takes to sign in.
const SIGNING_IN: Duration = Duration::from_secs(2);

/// The account as it is now.
pub fn now(app: &Shared) -> Account {
    Account {
        signed_in: app.settings().signed_in,
        opening: app.is_signing_in(),
    }
}

/// Starts signing in: the browser has it, and a moment later it's done.
pub async fn sign_in(State(app): State<Shared>, _me: Me) -> ApiResult<Json<Account>> {
    if app.settings().signed_in || !app.start_signing_in() {
        return Ok(Json(now(&app)));
    }
    app.publish(ServerEvent::Settings);
    let done = app.clone();
    tokio::spawn(async move {
        tokio::time::sleep(SIGNING_IN).await;
        let kept = done
            .update_settings(|s| {
                s.signed_in = true;
                Ok(())
            })
            .await;
        done.end_signing_in();
        if let Err(e) = kept {
            tracing::error!(error = %e.message, "couldn't keep that the person signed in");
        }
        done.publish(ServerEvent::Settings);
    });
    Ok(Json(now(&app)))
}

pub async fn sign_out(State(app): State<Shared>, _me: Me) -> ApiResult<Json<Account>> {
    app.update_settings(|s| {
        s.signed_in = false;
        Ok(())
    })
    .await?;
    app.publish(ServerEvent::Settings);
    Ok(Json(now(&app)))
}
