//! Whether kelve can do anything yet, the tour, a tab saying it's there,
//! stopping kelve, and deleting everything.

use axum::Json;
use axum::extract::State;
use axum::http::StatusCode;
use kelve_core::views::{Me as MeView, ServerEvent};

use crate::auth::{Me, Who};
use crate::error::ApiResult;
use crate::state::Shared;

pub async fn me(State(app): State<Shared>, _me: Me) -> ApiResult<Json<MeView>> {
    Ok(Json(MeView {
        toured: app.settings().toured,
        account: crate::api::account::now(&app),
        has_key: crate::model::ready(&app).await,
    }))
}

/// The tour was played or skipped: kelve opens at home from now on.
pub async fn toured(State(app): State<Shared>, _me: Me) -> ApiResult<StatusCode> {
    app.update_settings(|s| {
        s.toured = true;
        Ok(())
    })
    .await?;
    app.publish(ServerEvent::Settings);
    Ok(StatusCode::NO_CONTENT)
}

/// A tab out of sight, which lets its stream go, saying it's still open,
/// so kelve doesn't stop under it (`App::idle_for`).
pub async fn here(State(app): State<Shared>, _me: Me) -> StatusCode {
    app.here();
    StatusCode::NO_CONTENT
}

/// Stops kelve, as `kelve stop` asks: requests in flight finish first.
pub async fn stop(State(app): State<Shared>, _who: Who) -> StatusCode {
    tracing::info!("stopping, as asked");
    app.stop();
    StatusCode::ACCEPTED
}

/// Deletes everything kelve keeps: settings, keys, the session log, and
/// the person's rules. It can't be undone; the settings page says so.
pub async fn everything(State(app): State<Shared>, _me: Me) -> ApiResult<StatusCode> {
    let mut tx = app.db.begin().await?;
    kelve_store::delete_everything(&mut tx).await?;
    tx.commit().await?;
    app.reload().await?;
    app.publish(ServerEvent::Settings);
    tracing::info!("deleted everything, as asked");
    Ok(StatusCode::NO_CONTENT)
}
