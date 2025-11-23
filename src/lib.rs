use serde::{Deserialize, Serialize};

pub mod http_service;
pub mod rpc_service;
pub mod shorturl;
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppConfig {
    pub machine_id: u64,
    pub store_path: String,
    pub max_cache_capacity: u64,
    pub rpc: RpcConfig,
    pub http: HttpConfig,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HttpConfig {
    pub pod_prefix: String,
    pub pod_addr_template: String,
    pub service_name: String,
    pub addr: String,
    pub auto_forward: bool,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RpcConfig {
    pub salt: String,
    pub addr: String,
}
