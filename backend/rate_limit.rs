use crate::{
    ApiError, ApiResult,
    config::security::{ATTEMPT_WINDOW, MAX_PEERS},
};
use axum::http::StatusCode;
use std::{collections::HashMap, net::IpAddr, time::Instant};

#[derive(Default)]
pub struct Attempts(HashMap<IpAddr, (Instant, u8)>);

impl Attempts {
    pub fn charge(&mut self, peer: IpAddr, limit: u8) -> ApiResult<()> {
        self.0.retain(|_, (at, _)| at.elapsed() < ATTEMPT_WINDOW);
        if self.0.len() >= MAX_PEERS && !self.0.contains_key(&peer) {
            return Err(ApiError::busy());
        }
        let (_, used) = self.0.entry(peer).or_insert((Instant::now(), 0));
        if *used >= limit {
            return Err(ApiError::new(
                StatusCode::TOO_MANY_REQUESTS,
                "尝试次数过多，请一分钟后再试。",
            ));
        }
        *used += 1;
        Ok(())
    }

    pub fn clear(&mut self, peer: IpAddr) {
        self.0.remove(&peer);
    }
}
