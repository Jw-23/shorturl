use std::{
    env,
    fmt::Debug,
    sync::{Arc, atomic::AtomicU64},
};

use anyhow::{Context, anyhow};
use derive_builder::Builder;

#[derive(Debug, Builder)]
pub struct ShortUrl{
    #[builder(setter(custom))]
    machine_id: u64,
    #[builder(setter(custom))]
    sequence: Arc<AtomicU64>,
    #[builder(setter(custom))]
    db: Arc<rocksdb::DB>,
    #[builder(setter(custom))]
    harsher: harsh::Harsh,
}
impl ShortUrlBuilder {
    pub fn sequence(&mut self, start_index: u64) -> &mut Self {
        self.sequence = Some(Arc::new(AtomicU64::new(start_index)));
        self
    }
    // 获取HOSTNAME环境变量
    pub fn machine_id_from_env(&mut self) -> &mut Self {
        let hostname = env::var("HOSTNAME").unwrap_or(String::from("app-0"));
        let index = hostname.split("-").last().unwrap_or("0");
        let mix = index.parse::<u64>().unwrap_or(0);
        if mix > 1023 {
            panic!("expected machine id  is less than 1023, now is {}", mix)
        }
        self.machine_id = Some(mix);
        self
    }
    pub fn db(&mut self, db: rocksdb::DB) -> &mut Self {
        self.db = Some(Arc::new(db));
        self
    }
    pub fn salt(&mut self, salt: String) -> &mut Self {
        let harsher = harsh::HarshBuilder::new()
            .salt(salt)
            .length(6)
            .build()
            .unwrap();
        self.harsher = Some(harsher);
        self
    }
}

impl ShortUrl {
    pub async fn put_long_url(&self, long_url: String) -> anyhow::Result<String> {
        let current = self
            .sequence
            .fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let idx = self.machine_id << 38 | current;
        let result = self.harsher.encode(&[idx]);
        let db = self.db.clone();
        let key = result.clone();
        tokio::task::spawn_blocking(move || db.put(key.as_bytes(), long_url.as_bytes())).await??;
        anyhow::Ok(result)
    }
    pub async fn get_long_url(&self, short_url: String) -> anyhow::Result<String> {
        let db = self.db.clone();
        let result = tokio::task::spawn_blocking(move || db.get(short_url.as_bytes()))
            .await
            .context(anyhow!("tokio runtime error"))?
            .context("rocks db error")?
            .context("emty decoded content")?;
        anyhow::Ok(String::from_utf8(result).context("invlaid long url")?)
    }
    // 从shorturl还原机器码和增长序号
    pub async fn extract_short_url(&self, short_url: &str) -> anyhow::Result<u64> {
        let result = self
            .harsher
            .decode(short_url)
            .context(anyhow!("failed to extract short url"))?;
        let index = result.get(0).context("empty decode content")?;
        let machine_id = index >> 38;
        anyhow::Ok(machine_id)
    }
}

// 需要实现
#[async_trait::async_trait]
pub trait AsyncBackup: Send + Sync {
    async fn backup(
        &self,
        short_url: String,
        long_url: String,
    ) -> Result<(), Box<dyn std::error::Error>>;
}
#[derive(Debug)]
pub struct NoBackup;
