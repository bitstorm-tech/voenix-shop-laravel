use laravel::db::{self, DatabaseError};

/// Also matches a delete blocked by an `ON DELETE RESTRICT` key, which PostgreSQL 18 reports as `23001`.
pub fn is_foreign_key_violation(error: &laravel::Error) -> bool {
    db::is_foreign_key_violation(error)
        || error
            .downcast_ref::<DatabaseError>()
            .and_then(DatabaseError::as_server_error)
            .is_some_and(|error| error.code.as_deref() == Some("23001"))
}
