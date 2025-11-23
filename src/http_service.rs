use std::{sync::Arc, time::Duration};

use crate::{
    AppConfig, rpc_service::short_url::generate_client::GenerateClient, shorturl::ShortUrl,
};
#[derive(Debug, Clone)]
pub struct AppSate {
    // 内部持有服务
    inner: Arc<ShortUrl>,
    config: AppConfig,
    cache: Cache<String, String>,
}
impl AppSate {
    pub fn new(svc: Arc<ShortUrl>, config: AppConfig) -> Self {
        Self {
            inner: svc,
            cache: Cache::builder()
                .max_capacity(config.max_cache_capacity)
                .time_to_live(Duration::from_hours(1))
                .build(),
            config: config,
        }
    }
}
use anyhow::{Context, anyhow};
use axum::{
    Router,
    extract::{Path, State},
    http::StatusCode,
    routing::get,
};
use moka::future::Cache;
use tokio::net::TcpListener;
use tonic::Request;
use tracing::{info, instrument, trace, warn};
pub async fn new_http_app(app_state: AppSate) -> anyhow::Result<()> {
    let listener = TcpListener::bind(&app_state.config.http.addr)
        .await
        .context(anyhow!("failed to bind {}", &app_state.config.http.addr))?;
    let app = Router::new()
        .route("/shorturl/{url}", get(put_long_url))
        .route("/longurl/{url}", get(get_long_url))
        .with_state(app_state);
    axum::serve(listener, app)
        .with_graceful_shutdown(async {
            tokio::signal::ctrl_c().await.unwrap();
            info!("shut down the http server")
        })
        .await
        .unwrap();
    anyhow::Ok(())
}
async fn put_long_url(
    Path(url): Path<String>,
    State(state): State<AppSate>,
) -> Result<String, StatusCode> {
    if let Some(res) = state.cache.get(&url).await {
        Ok(res)
    } else {
        let short_url = state
            .inner
            .put_long_url(url.clone())
            .await
            .map_err(|_| StatusCode::NOT_FOUND)?;
        state.cache.insert(url, short_url.clone()).await;
        Ok(short_url)
    }
}
#[instrument]
async fn get_long_url(
    Path(url): Path<String>,
    State(state): State<AppSate>,
) -> Result<String, StatusCode> {
    let config = &state.config.http;
    let machine_id = state.inner.extract_short_url(&url).await.map_err(|err| {
        warn!("failed to  extract machine_id: {}", err);
        StatusCode::BAD_REQUEST
    })?;
    trace!("machine_id: {}", machine_id);
    if machine_id == state.config.machine_id {
        state.inner.get_long_url(url).await.map_err(|err| {
            warn!("faield to query: {}", err);
            StatusCode::BAD_REQUEST
        })
    } else if state.config.http.auto_forward {
        let pod_name = format!("{}-{}", config.pod_prefix, machine_id);
        let node_addr = config
            .pod_addr_template
            .replace("%hostname", &pod_name)
            .replace("%service", &config.service_name)
            .replace("%addr", &state.config.rpc.addr);
        rpc_get_long_url(node_addr, url)
            .await
            .map_err(|_| StatusCode::BAD_REQUEST)
    } else {
        Err(StatusCode::BAD_REQUEST)
    }
}
async fn rpc_get_long_url(addr: String, short_url: String) -> anyhow::Result<String> {
    let mut client = GenerateClient::connect(addr.clone())
        .await
        .context("failed to. build rpc client")?;
    client
        .get_long_url(Request::new(crate::rpc_service::short_url::ShortUrl {
            short_url,
        }))
        .await
        .map(|resp| resp.into_inner().long_url)
        .context(anyhow!("failed to query long url from {}", addr))
}
