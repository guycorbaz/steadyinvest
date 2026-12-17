//! The e-mail settings. Each change adds a record; the latest one applies.

use crate::members::administrator_acts;
use crate::{Change, Store, StoreError};
use jiff::Timestamp;
use jiff_sqlx::ToSqlx;
use sqlx::Row;
use uuid::Uuid;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MailSettings {
    pub host: String,
    pub port: u16,
    pub encryption: String,
    pub user: Option<String>,
    pub sender: String,
}

impl Store {
    pub async fn mail_settings(&self) -> Result<Option<MailSettings>, StoreError> {
        let row = sqlx::query(
            "SELECT host, port, encryption, user_name, sender FROM mail_settings \
             ORDER BY saved_at DESC, id DESC LIMIT 1",
        )
        .fetch_optional(&self.pool)
        .await?;
        Ok(row
            .map(|r| {
                let port: i32 = r.try_get("port")?;
                Ok::<_, sqlx::Error>(MailSettings {
                    host: r.try_get("host")?,
                    port: u16::try_from(port).map_err(|e| sqlx::Error::Decode(e.into()))?,
                    encryption: r.try_get("encryption")?,
                    user: r.try_get("user_name")?,
                    sender: r.try_get("sender")?,
                })
            })
            .transpose()?)
    }

    pub async fn add_mail_settings(
        &self,
        new: &MailSettings,
        author: Uuid,
        now: Timestamp,
    ) -> Result<Change, StoreError> {
        let mut tx = self.pool.begin().await?;
        if !administrator_acts(&mut tx, author).await? {
            return Ok(Change::NotAllowed);
        }
        sqlx::query(
            "INSERT INTO mail_settings \
             (id, host, port, encryption, user_name, sender, author_id, saved_at) \
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8)",
        )
        .bind(Uuid::now_v7())
        .bind(&new.host)
        .bind(i32::from(new.port))
        .bind(&new.encryption)
        .bind(&new.user)
        .bind(&new.sender)
        .bind(author)
        .bind(now.to_sqlx())
        .execute(&mut *tx)
        .await?;
        tx.commit().await?;
        Ok(Change::Done)
    }
}
