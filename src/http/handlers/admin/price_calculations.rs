use laravel::prelude::*;

use crate::support::pricing::{self, CalculatedPrice, PriceInput};

pub async fn store(Valid(input): Valid<PriceInput>) -> laravel::Result<Json<CalculatedPrice>> {
    Ok(Json(pricing::prepare(input).await?))
}
