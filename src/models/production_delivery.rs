use laravel::db::Condition;
use laravel::model::{BelongsTo, model, update};
use laravel::time::Timestamp;

use crate::models::{ProductionDestination, ProductionJob};

/// One upload of an SFTP job's PDF to one enabled destination of its supplier. It is closed only
/// once the server accepted the file; attempts are unbounded and record a bounded code.
#[model]
pub struct ProductionDelivery {
    pub id: i64,
    pub production_job_id: i64,
    pub production_destination_id: i64,
    #[default]
    pub attempt_count: i32,
    pub last_error_code: Option<String>,
    pub created_at: Timestamp,
    pub delivered_at: Option<Timestamp>,

    #[belongs_to]
    pub production_job: BelongsTo<ProductionJob>,
    #[belongs_to]
    pub production_destination: BelongsTo<ProductionDestination>,
}

impl ProductionDelivery {
    /// Counts an attempt; `false` when the delivery was closed or its order's production stopped
    /// meanwhile.
    pub async fn start_attempt(&self) -> laravel::Result<bool> {
        Ok(update!(Self::query().filter(Self::active(self.id)) { attempt_count += 1 }).await? > 0)
    }

    pub async fn record_failure(&self, code: &str) -> laravel::Result<()> {
        update!(Self::query().filter(Self::active(self.id)) {
            last_error_code: code
        })
        .await?;

        Ok(())
    }

    /// Closes the delivery; `false` when it was closed already, so a caller sends its mail once.
    pub async fn mark_delivered(&self) -> laravel::Result<bool> {
        let closed = update!(Self::query().filter(Self::open(self.id)) {
            delivered_at: laravel::now(),
            last_error_code: None::<String>,
        })
        .await?;

        Ok(closed > 0)
    }

    /// Deliveries of a job whose order's production was not stopped.
    pub fn is_active() -> Condition {
        Self::production_job_id.is_in(
            ProductionJob::query()
                .filter(ProductionJob::is_active())
                .select_column(ProductionJob::id),
        )
    }

    fn open(id: i64) -> Condition {
        Self::id.eq(id) & Self::delivered_at.is_null()
    }

    fn active(id: i64) -> Condition {
        Self::open(id) & Self::is_active()
    }
}
