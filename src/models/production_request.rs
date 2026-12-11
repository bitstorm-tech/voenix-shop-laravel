use laravel::db::{self, Condition, values};
use laravel::model::{BelongsTo, Faker, IntoCreate, create, factory, model, update};
use laravel::time::Timestamp;

use crate::models::Order;

/// A paid order's claim to be produced: written in the paid transition, so it commits with the
/// payment or not at all. The worker splits it into jobs later; it is open while `processed_at`
/// is unset, and there is no in-progress state that could strand.
#[model]
pub struct ProductionRequest {
    pub id: i64,
    pub order_id: i64,
    #[default]
    pub attempt_count: i32,
    pub last_error_code: Option<String>,
    pub created_at: Timestamp,
    pub processed_at: Option<Timestamp>,
    /// Set when the order was cancelled: every production stage skips the request and its jobs.
    pub cancelled_at: Option<Timestamp>,

    #[belongs_to]
    pub order: BelongsTo<Order>,
}

impl ProductionRequest {
    /// Asks for the production of a paid order in the caller's transaction: one cheap row, no
    /// order read, no routing. Repeating it changes nothing.
    pub async fn request(order_id: i64) -> laravel::Result<()> {
        db::table("production_requests")
            .insert_or_ignore(values! { order_id: order_id })
            .await?;

        Ok(())
    }

    /// Counts an attempt; `false` when another run processed the request meanwhile.
    pub async fn start_attempt(&self) -> laravel::Result<bool> {
        Ok(update!(Self::query().filter(Self::open(self.id)) { attempt_count += 1 }).await? > 0)
    }

    pub async fn record_failure(&self, code: &str) -> laravel::Result<()> {
        update!(Self::query().filter(Self::open(self.id)) {
            last_error_code: code
        })
        .await?;

        Ok(())
    }

    pub async fn mark_processed(&self) -> laravel::Result<()> {
        update!(Self::query().filter(Self::open(self.id)) {
            processed_at: laravel::now(),
            last_error_code: None::<String>,
        })
        .await?;

        Ok(())
    }

    /// Stops the production of a cancelled order in the caller's transaction: every stage skips
    /// the request and the jobs under it. What a stage already handed out is not taken back. An
    /// order without a request, and one already stopped, is left as it is.
    pub async fn cancel(order_id: i64) -> laravel::Result<()> {
        update!(Self::query().filter(Self::order_id.eq(order_id) & Self::cancelled_at.is_null()) {
            cancelled_at: laravel::now()
        })
        .await?;

        Ok(())
    }

    /// Open and not stopped: what the split may still work on.
    pub fn is_open() -> Condition {
        Self::processed_at.is_null() & Self::cancelled_at.is_null()
    }

    fn open(id: i64) -> Condition {
        Self::id.eq(id) & Self::is_open()
    }
}

#[factory(ProductionRequest)]
pub struct ProductionRequestFactory;

impl ProductionRequestFactory {
    fn definition(_: &mut Faker) -> impl IntoCreate<ProductionRequest> {
        create!(ProductionRequest {
            order: Order::factory()
        })
    }
}
