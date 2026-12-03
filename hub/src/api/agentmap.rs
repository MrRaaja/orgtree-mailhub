//! Fork feature (MrRaaja): the Agent map of an agent session, read from a JSON file a collector on the
//! hub's machine writes (`<HUB_AGENT_MAP_DIR>/<slug>.json`, default /agent-map). Only a person may read it.
use std::sync::Arc;

use http::StatusCode;
use serde_json::{json, Value};

use super::{ok, refuse, ApiResult, Hub, Req};
use crate::{auth, db};

const MAX_FILE: u64 = 1024 * 1024;

pub async fn agent_map(hub: &Arc<Hub>, req: &mut Req) -> ApiResult {
    let pairs = auth::pairs(req.auth_header());
    let c = hub.db.get().await?;
    let slugs = auth::authenticate(&c, &pairs).await?;
    if slugs.is_empty() { return refuse(StatusCode::UNAUTHORIZED, "no valid org credentials"); }
    if db::query_opt(&c, "SELECT 1 FROM identities WHERE slug = ANY($1) AND kind = 'person'", &[&slugs]).await?.is_none() {
        return refuse(StatusCode::FORBIDDEN, "agent maps are for people");
    }
    let slug = req.query("slug").unwrap_or("").to_string();
    if slug.is_empty() || slug.starts_with('.') || slug.len() > 200
        || !slug.chars().all(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '.' | '-' | '_')) {
        return refuse(StatusCode::UNPROCESSABLE_ENTITY, "invalid slug");
    }
    let dir = std::env::var("HUB_AGENT_MAP_DIR").unwrap_or_else(|_| "/agent-map".into());
    let path = format!("{dir}/{slug}.json");
    let map = match tokio::fs::metadata(&path).await {
        Ok(m) if m.len() <= MAX_FILE => match tokio::fs::read(&path).await {
            Ok(bytes) => serde_json::from_slice::<Value>(&bytes).unwrap_or(Value::Null),
            Err(_) => Value::Null,
        },
        _ => Value::Null,
    };
    ok(json!({ "map": map }))
}
