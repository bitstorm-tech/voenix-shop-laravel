use laravel::db::{self, sqlx};

/// Also matches a delete blocked by an `ON DELETE RESTRICT` key, which PostgreSQL 18 reports as `23001`.
pub fn is_foreign_key_violation(error: &laravel::Error) -> bool {
    db::is_foreign_key_violation(error)
        || matches!(
            error.downcast_ref::<sqlx::Error>(),
            Some(sqlx::Error::Database(error)) if error.code().as_deref() == Some("23001")
        )
}
