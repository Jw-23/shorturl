use std::sync::Arc;

use tonic::{Response, Status};

use crate::{
    rpc_service::short_url::{LongUrl, generate_server::Generate},
    shorturl::ShortUrl,
};

pub mod short_url {
    tonic::include_proto!("shorturl");
}
// 为short url提供rpc服务仅仅用于内部节点通信
pub struct ShortUrlRpc {
    inner: Arc<ShortUrl>,
}
impl ShortUrlRpc {
    pub fn new(short_url_servcie: Arc<ShortUrl>) -> Self {
        Self {
            inner: short_url_servcie,
        }
    }
}
#[tonic::async_trait]
impl Generate for ShortUrlRpc {
    async fn put_long_url(
        &self,
        long_url: tonic::Request<LongUrl>,
    ) -> Result<Response<short_url::ShortUrl>, Status> {
        self.inner
            .put_long_url(long_url.into_inner().long_url)
            .await
            .map(|resp| Response::new(short_url::ShortUrl { short_url: resp }))
            .map_err(|err| Status::internal(err.to_string()))
    }
    async fn get_long_url(
        &self,
        long_url: tonic::Request<short_url::ShortUrl>,
    ) -> Result<Response<LongUrl>, Status> {
        self.inner
            .put_long_url(long_url.into_inner().short_url)
            .await
            .map(|resp| Response::new(short_url::LongUrl { long_url: resp }))
            .map_err(|err| Status::internal(err.to_string()))
    }
}
