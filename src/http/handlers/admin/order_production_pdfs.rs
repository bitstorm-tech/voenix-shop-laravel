use laravel::http::Download;
use laravel::inertia;
use laravel::prelude::*;

use crate::models::{OrderPolicy, User};
use crate::support::production::pdf::{self, PdfError};
use crate::support::production::{ProductionOrder, SourceError};

/// One supplier's production PDF, rendered from the order as it is now and stored nowhere, so an
/// admin can check it before the pipeline generates its own copy. A data problem of the order
/// sends the admin back with the reason instead.
pub async fn show(
    user: Authenticated<User>,
    Params((order_id, supplier_id)): Params<(i64, i64)>,
) -> laravel::Result<Response> {
    user.authorize(OrderPolicy::manage, ()).await?;

    let rendered = match ProductionOrder::load(order_id).await {
        Ok(order) if order.share(supplier_id).is_empty() => return Err(laravel::abort(404)),
        Ok(order) => pdf::render(&order, supplier_id).await?,
        Err(SourceError::NotFound) => return Err(laravel::abort(404)),
        Err(SourceError::Invalid) => Err(PdfError::InvalidSource),
        Err(SourceError::Unavailable) => return Err(laravel::abort(503)),
    };
    let error = match rendered {
        Ok(bytes) => {
            return Ok(Download::new(format!("ORD-{order_id}-supplier-{supplier_id}.pdf"), bytes).into_response());
        }
        Err(error) => error,
    };
    inertia::flash(
        "toast",
        match error {
            PdfError::MissingImage => "An ordered item has no usable production image.",
            PdfError::UnreadableImage => "An ordered item's production image cannot be read.",
            PdfError::InvalidSource => "The order carries production data no document can be laid out from.",
            PdfError::RenderFailure => {
                "The production document could not be rendered. This is a server fault; the details are in the server log."
            }
        },
    )?;

    Ok(Redirect::back().into_response())
}
