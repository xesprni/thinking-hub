use crate::{ApiError, ApiResult, storage::Db};
use rusqlite::{OptionalExtension, TransactionBehavior, params};
use uuid::Uuid;
use webauthn_rs::prelude::{AuthenticationResult, Passkey};

pub(super) fn already_initialized() -> ApiError {
    ApiError::conflict("写作台已完成初始化，请使用通行密钥登录。")
}

pub(crate) async fn is_initialized(db: &Db) -> ApiResult<bool> {
    db.run(|conn| {
        Ok(conn.query_row(
            "SELECT EXISTS(SELECT 1 FROM author_passkey WHERE owner=1)",
            [],
            |r| r.get(0),
        )?)
    })
    .await
}

pub(super) async fn enroll(db: &Db, rp_id: String, owner: Uuid, key: Passkey) -> ApiResult<()> {
    db.run(move |conn| {
        let public = serde_json::to_string(&key).map_err(ApiError::internal)?;
        // 初始化资格以提交时的数据库唯一约束为准，两个窗口同时验证也只能绑定一次。
        let rows = conn.execute(
            "INSERT INTO author_passkey (owner, user_handle, rp_id, passkey)
             VALUES (1, ?1, ?2, ?3) ON CONFLICT(owner) DO NOTHING",
            params![owner.to_string(), rp_id, public],
        )?;
        if rows == 0 {
            return Err(already_initialized());
        }
        Ok(())
    })
    .await
}

pub(super) async fn registered_key(db: &Db, rp_id: String) -> ApiResult<(Uuid, Passkey)> {
    db.run(move |conn| {
        let row: Option<(String, String, String)> = conn
            .query_row(
                "SELECT user_handle,rp_id,passkey FROM author_passkey WHERE owner=1",
                [],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
            )
            .optional()?;
        let (owner, registered_rp, public) =
            row.ok_or_else(|| ApiError::conflict("请先初始化写作台。"))?;
        if rp_id != registered_rp {
            return Err(ApiError::conflict("请使用初次绑定通行密钥时的站点域名。"));
        }
        Ok((
            Uuid::parse_str(&owner).map_err(ApiError::internal)?,
            serde_json::from_str(&public).map_err(ApiError::internal)?,
        ))
    })
    .await
}

pub(super) async fn confirm_login(
    db: &Db,
    owner: Uuid,
    rp_id: String,
    result: AuthenticationResult,
) -> ApiResult<()> {
    db.run(move |conn| {
        let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
        let (public, last): (String, u32) = tx
            .query_row(
                "SELECT passkey, last_counter FROM author_passkey
                 WHERE owner=1 AND user_handle=?1 AND rp_id=?2",
                params![owner.to_string(), rp_id],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()?
            .ok_or_else(super::invalid_credential)?;
        let mut key: Passkey = serde_json::from_str(&public).map_err(ApiError::internal)?;
        // 同步型通行密钥可能一直返回 0；支持计数的设备须比数据库最新值大，防止并发结果回退。
        let counter = result.counter();
        if (last > 0 || counter > 0) && counter <= last {
            return Err(super::invalid_credential());
        }
        let changed = key
            .update_credential(&result)
            .ok_or_else(super::invalid_credential)?;
        if changed || counter != last {
            tx.execute(
                "UPDATE author_passkey SET passkey=?1, last_counter=?2 WHERE owner=1",
                params![
                    serde_json::to_string(&key).map_err(ApiError::internal)?,
                    counter
                ],
            )?;
        }
        tx.commit()?;
        Ok(())
    })
    .await
}
