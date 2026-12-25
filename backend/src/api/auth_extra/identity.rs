//! Bước cuối chung cho GitHub và Google: liên kết tài khoản hoặc mở khóa bằng tài khoản đã liên kết.

use crate::auth::session::{issue_session, IssuedSession, ACTIVE_STAGE_TTL};
use crate::auth::unix_now;
use crate::db::linked_repo::{self, LinkedAccount};
use crate::db::auth_repo;
use crate::error::AppError;
use crate::state::AppState;

#[derive(Clone, Copy, PartialEq, Eq, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Mode {
    Link,
    Recover,
}

pub fn account(provider: &str, sub: String, handle: &str, avatar: Option<&str>) -> LinkedAccount {
    LinkedAccount {
        provider: provider.into(),
        provider_sub: sub,
        handle: handle.into(),
        avatar_url: avatar.filter(|u| u.starts_with("https://")).map(str::to_string),
        linked_at: unix_now(),
    }
}

pub async fn link(st: &AppState, acc: LinkedAccount) -> Result<LinkedAccount, AppError> {
    st.db.run(move |conn| linked_repo::upsert_linked(conn, &acc).map(|()| acc)).await
}

/// Chưa liên kết thì không mở luồng khôi phục, khỏi gọi ra ngoài vô ích.
pub async fn ensure_recoverable(st: &AppState, provider: &'static str) -> Result<(), AppError> {
    let ok = st.db.run(move |conn| {
        Ok(auth_repo::get_auth_config(conn)?.is_some() && linked_repo::get_linked(conn, provider)?.is_some())
    }).await?;
    if ok { Ok(()) } else { Err(AppError::BadRequest("Chưa liên kết tài khoản này để khôi phục.".into())) }
}

/// So khớp theo mã định danh cố định (`sub`), không theo tên hay email vì chúng đổi được.
pub async fn recover(st: &AppState, acc: LinkedAccount) -> Result<IssuedSession, AppError> {
    let key = st.config.master_key;
    st.db.run(move |conn| {
        let linked = linked_repo::get_linked(conn, &acc.provider)?;
        if auth_repo::get_auth_config(conn)?.is_none() || linked.is_none_or(|l| l.provider_sub != acc.provider_sub) {
            tracing::warn!("Từ chối khôi phục: tài khoản {} không khớp tài khoản đã liên kết", acc.provider);
            return Err(AppError::Forbidden("Tài khoản này không khớp với tài khoản đã liên kết.".into()));
        }
        issue_session(conn, &key, "active", ACTIVE_STAGE_TTL)
    }).await
}
