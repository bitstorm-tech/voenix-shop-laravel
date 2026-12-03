use laravel::queue::{Queueable, job};

use crate::support::spod::sync;

/// One sync run of a Spreadconnect destination. `owner` is the token of the lock `sync::start`
/// took, which the run releases when it ends.
#[derive(Queueable)]
pub struct SyncSpodCatalog {
    pub production_destination_id: i64,
    pub owner: String,
}

// A run paces itself to the partner's rate limit and calibrates every new product type, so it may
// take far longer than a request.
#[job(timeout = 3.hours())]
impl SyncSpodCatalog {
    async fn handle(self) -> laravel::Result<()> {
        sync::run(self.production_destination_id, &self.owner).await
    }
}
