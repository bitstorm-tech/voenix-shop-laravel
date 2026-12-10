use laravel::config::database::{ConnectionConfig, Database};
use laravel::config::{self, Env};

#[config::section]
fn database(env: &Env) -> Database {
    let mut database = Database::from_env(env);

    // A session stuck behind a lock or on a runaway statement would otherwise hold its pool slot for good...
    database
        .add_connection(
            "postgres",
            ConnectionConfig::new("postgres://postgres@127.0.0.1/laravel")
                .max_connections(20)
                .initialize("SET lock_timeout = '10s'")
                .initialize("SET statement_timeout = '30s'"),
        )
        .apply_env(env);

    database
}
