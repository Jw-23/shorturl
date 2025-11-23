use anyhow::{Context, anyhow};
use config::Config;
use rocksdb::Options;
use shorturl::{
    AppConfig,
    http_service::{AppSate, new_http_app},
    rpc_service::{ShortUrlRpc, short_url::generate_server::GenerateServer},
    shorturl::ShortUrlBuilder,
};
use std::{env, sync::Arc};
use tonic::transport::Server;
use tracing::{info, trace};

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    dotenv::dotenv().unwrap();
    tracing_subscriber::fmt()
        .with_max_level(tracing::Level::INFO)
        .init();
    info!("enable log tool");
    // 查询配置文件
    let settings = Config::builder()
        .add_source(config::File::with_name("./Config"))
        .add_source(config::Environment::with_prefix("APP"))
        .build()
        .unwrap();
    let mut gload_config: AppConfig = settings.try_deserialize().unwrap();
    // 用本地环境变量覆盖
    gload_config.machine_id = env::var("HOSTNAME")
        .unwrap_or(String::from("0"))
        .parse::<u64>()
        .unwrap_or(0);
    // 数据存储的目录
    let path = &gload_config.store_path;
    trace!(db_path=path);
    {
        let db = rocksdb::DB::open_default(path).unwrap();
        let short_url = ShortUrlBuilder::default()
            .db(db)
            .salt(gload_config.rpc.salt.clone())
            .sequence(0)
            .machine_id_from_env()
            .build()
            .unwrap();
        let short_url_servcie = Arc::new(short_url);
        let app_tate = AppSate::new(short_url_servcie.clone(), gload_config.clone());
        tokio::spawn(async move {
            new_http_app(app_tate)
                .await
                .context(anyhow!("failed to start up server"))
                .unwrap();
        })
        .await
        .context("failed to start up http thread")?;
        let rpc_addr = gload_config.rpc.addr.parse()?;
        Server::builder()
            .add_service(GenerateServer::new(ShortUrlRpc::new(
                short_url_servcie.clone(),
            )))
            .serve_with_shutdown(rpc_addr, async {
                tokio::signal::ctrl_c().await.unwrap();
                info!("the rpc server has shut down")
            })
            .await
            .context("failed to start rpc server")?;
    }
    rocksdb::DB::destroy(&Options::default(), &path).context("delete db failed")?;
    anyhow::Ok(())
}
