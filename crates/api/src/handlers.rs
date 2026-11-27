use axum::{
    body::Body,
    extract::{Path, Query, Request, State},
    http::{header::CONTENT_TYPE, Response, StatusCode},
    middleware,
    routing::{get, post},
    Json, Router,
};
use serde::Deserialize;
use std::collections::HashMap;
use std::sync::Arc;
use tokio::sync::{broadcast, Mutex};
use tokio_stream::{StreamExt, wrappers::BroadcastStream};

use crate::{SessionExtractor, SessionState};
use crate::dto::{
    CommandDto, CommandResultDto, ExperimentConfigDto, ExperimentRunDto, EventsFilter, MultiSeedBody,
    PageDto, PerturbationDto, SnapshotInfoDto, SnapshotLoadResultDto,
};

fn session_from_req(req: &Request<Body>) -> Result<SessionState, StatusCode> {
    req.extensions()
        .get::<SessionState>()
        .cloned()
        .ok_or(StatusCode::INTERNAL_SERVER_ERROR)
}

pub async fn status(SessionExtractor(session): SessionExtractor) -> Result<Json<crate::dto::StatusDto>, StatusCode> {
    let session = session.lock().await;
    Ok(Json(session.status()))
}

pub async fn world(SessionExtractor(session): SessionExtractor) -> Result<Json<crate::dto::StatusDto>, StatusCode> {
    let session = session.lock().await;
    Ok(Json(session.status()))
}

pub async fn agents(
    SessionExtractor(session): SessionExtractor,
    Query(pagination): Query<Pagination>,
) -> Result<Json<crate::dto::PageDto<crate::dto::AgentDto>>, StatusCode> {
    let session = session.lock().await;
    Ok(Json(session.agents(pagination.page, pagination.limit)))
}

pub async fn agent(
    SessionExtractor(session): SessionExtractor,
    Path(id): Path<String>,
) -> Result<Json<crate::dto::AgentDetailDto>, StatusCode> {
    let session = session.lock().await;
    match session.agent(&id) {
        Some(a) => Ok(Json(a)),
        None => Err(StatusCode::NOT_FOUND),
    }
}

pub async fn companies(SessionExtractor(session): SessionExtractor) -> Result<Json<Vec<crate::dto::CompanyDto>>, StatusCode> {
    let session = session.lock().await;
    Ok(Json(session.companies()))
}

pub async fn company(
    SessionExtractor(session): SessionExtractor,
    Path(id): Path<String>,
) -> Result<Json<crate::dto::CompanyDto>, StatusCode> {
    let session = session.lock().await;
    match session.company(&id) {
        Some(c) => Ok(Json(c)),
        None => Err(StatusCode::NOT_FOUND),
    }
}

pub async fn districts(SessionExtractor(session): SessionExtractor) -> Result<Json<Vec<crate::dto::DistrictDto>>, StatusCode> {
    let session = session.lock().await;
    Ok(Json(session.districts()))
}

pub async fn market(SessionExtractor(session): SessionExtractor) -> Result<Json<crate::dto::MarketDto>, StatusCode> {
    let session = session.lock().await;
    Ok(Json(session.market()))
}

pub async fn metrics(SessionExtractor(session): SessionExtractor) -> Result<Json<crate::dto::MetricsDto>, StatusCode> {
    let session = session.lock().await;
    let metrics = n_simulation::metrics::SimulationMetrics::snapshot(&session.world.state);
    Ok(Json(crate::dto::MetricsDto::from(&metrics)))
}

pub async fn metrics_history(
    SessionExtractor(session): SessionExtractor,
) -> Result<Json<Vec<crate::dto::MetricsDto>>, StatusCode> {
    let session = session.lock().await;
    Ok(Json(session.metrics_history()))
}

pub async fn cognition(SessionExtractor(session): SessionExtractor) -> Result<Json<crate::dto::CognitionDto>, StatusCode> {
    let session = session.lock().await;
    Ok(Json(session.cognition()))
}

pub async fn events(
    SessionExtractor(session): SessionExtractor,
    Query(filter): Query<EventsFilter>,
) -> Result<Json<crate::dto::PageDto<crate::dto::EventDto>>, StatusCode> {
    let session = session.lock().await;
    let mut all: Vec<crate::dto::EventDto> = session
        .world
        .state
        .events
        .iter()
        .rev()
        .map(crate::dto::EventDto::from)
        .collect();

    if let Some(since) = filter.since_tick {
        all.retain(|e| e.tick >= since);
    }
    if let Some(ref et) = filter.event_type {
        all.retain(|e| e.event_type == *et);
    }
    if let Some(ref aid) = filter.agent_id {
        all.retain(|e| e.entities.contains(aid));
    }
    if let Some(ref cid) = filter.company_id {
        all.retain(|e| e.entities.contains(cid));
    }
    if let Some(limit) = filter.limit {
        let limit = limit.clamp(1, crate::session::MAX_RUN_TICKS.max(1000) as u64);
        all.truncate(limit as usize);
    }

    let total = all.len();
    let page = 1u64;
    let limit = filter.limit.unwrap_or(50).clamp(1, crate::dto::MAX_PAGE_SIZE);
    let start = 0usize;
    let end = (start + limit as usize).min(total);
    Ok(Json(crate::dto::PageDto {
        items: all[start..end].to_vec(),
        total,
        page,
        limit,
        has_more: end < total,
    }))
}

pub async fn command(
    SessionExtractor(session): SessionExtractor,
    Json(cmd): Json<CommandDto>,
) -> Result<Json<CommandResultDto>, StatusCode> {
    let mut session = session.lock().await;
    let result = session.command(cmd);
    Ok(Json(result))
}

#[derive(Debug, Deserialize)]
pub struct SaveSnapshotBody {
    #[serde(default)]
    pub label: Option<String>,
}

pub async fn save_snapshot(
    SessionExtractor(session): SessionExtractor,
    Json(body): Json<SaveSnapshotBody>,
) -> Result<Json<SnapshotInfoDto>, StatusCode> {
    let guard = session.lock().await;
    let json = guard.snapshot_json();
    Ok(Json(SnapshotInfoDto {
        label: body.label.unwrap_or_else(|| format!("snapshot-{}", guard.current_tick())),
        tick: guard.current_tick(),
        seed: guard.seed(),
        size_bytes: json.len(),
    }))
}

pub async fn load_snapshot(
    SessionExtractor(session): SessionExtractor,
    Json(body): Json<crate::dto::SnapshotLoadBody>,
) -> Result<Json<SnapshotLoadResultDto>, StatusCode> {
    let mut session = session.lock().await;
    let snapshot = body.snapshot.trim();
    if snapshot.is_empty() {
        return Err(StatusCode::BAD_REQUEST);
    }
    let result = session.command(crate::dto::CommandDto::LoadSnapshot {
        snapshot: snapshot.to_string(),
    });
    match result {
        CommandResultDto::Ok { .. } => Ok(Json(SnapshotLoadResultDto {
            restored: true,
            tick: session.current_tick(),
            seed: session.seed(),
            num_agents: session.world.state.agents.len(),
            num_companies: session.world.state.companies.len(),
        })),
        CommandResultDto::Rejected { .. } => Err(StatusCode::BAD_REQUEST),
    }
}

pub async fn run_experiment(
    SessionExtractor(session): SessionExtractor,
    Json(config): Json<ExperimentConfigDto>,
) -> Result<Json<crate::dto::ExperimentRunDto>, StatusCode> {
    let session = session.lock().await;
    let result = session.run_experiment(config);
    Ok(Json(crate::dto::ExperimentRunDto {
        seed: result.config.seed,
        num_agents: result.config.num_agents,
        num_companies: result.config.num_companies,
        ticks: result.config.ticks,
        cognition_enabled: result.config.cognition_enabled,
        final_metrics: result.final_metrics,
        time_series_points: result.time_series.len(),
        perturbations_applied: result.perturbations_applied.clone(),
    }))
}

pub async fn run_multi_seed(
    SessionExtractor(session): SessionExtractor,
    Json(payload): Json<crate::dto::MultiSeedBody>,
) -> Result<Json<n_simulation::metrics::AggregatedMetrics>, StatusCode> {
    let session = session.lock().await;
    let aggregated = session.run_multi_seed(payload.seeds, payload.config);
    Ok(Json(aggregated))
}

pub fn router() -> Router<()> {
    Router::new()
        .route("/api/status", get(status))
        .route("/api/world", get(world))
        .route("/api/agents", get(agents))
        .route("/api/agents/:id", get(agent))
        .route("/api/companies", get(companies))
        .route("/api/companies/:id", get(company))
        .route("/api/districts", get(districts))
        .route("/api/market", get(market))
        .route("/api/metrics", get(metrics))
        .route("/api/metrics/history", get(metrics_history))
        .route("/api/cognition", get(cognition))
        .route("/api/events", get(events))
        .route("/api/events/stream", get(event_stream))
        .route("/api/command", post(command))
        .route("/api/snapshot/save", post(save_snapshot))
        .route("/api/snapshot/load", post(load_snapshot))
        .route("/api/experiment/run", post(run_experiment))
        .route("/api/experiment/multi-seed", post(run_multi_seed))
}

pub async fn event_stream(
    SessionExtractor(session): SessionExtractor,
) -> Result<Response<Body>, StatusCode> {
    let rx = session.lock().await.event_tx.subscribe();
    drop(session);
    let stream = BroadcastStream::new(rx)
        .map(|result| match result {
            Ok(e) => {
                let json = serde_json::to_string(&e).unwrap_or_default();
                Ok::<_, std::convert::Infallible>(format!("data: {}\n\n", json))
            }
            Err(_) => Ok::<_, std::convert::Infallible>("".to_string()),
        });
    let body = Body::from_stream(stream);
    let mut response = Response::new(body);
    response
        .headers_mut()
        .insert(CONTENT_TYPE, "text/event-stream; charset=utf-8".parse().unwrap());
    Ok(response)
}
