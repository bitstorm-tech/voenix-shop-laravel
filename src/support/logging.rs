use laravel::db::sqlx;

/// What a log line may say about a caught error: its type, the database's code when it has one,
/// and where it arose. Never its message, which can quote an input, a partner's answer or a row.
pub fn error_details(error: &laravel::Error) -> String {
    let mut details = error.type_name().to_owned();
    if let Some(code) = database_code(error) {
        details.push_str(&format!(" code={code}"));
    } else if let Some(io) = error.downcast_ref::<std::io::Error>() {
        details.push_str(&format!(" kind={:?}", io.kind()));
    }
    if let Some(location) = error.location() {
        details.push_str(&format!(" at {location}"));
    }

    details
}

fn database_code(error: &laravel::Error) -> Option<String> {
    let code = error.downcast_ref::<sqlx::Error>()?.as_database_error()?.code()?;

    Some(code.into_owned())
}
