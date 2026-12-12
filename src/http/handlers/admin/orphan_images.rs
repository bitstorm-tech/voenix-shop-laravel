use laravel::head::{self, Head};
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;

use crate::models::{PrintImagePolicy, User};
use crate::support::images::Visibility;
use crate::support::images::orphans::{self, Location};

#[laravel::input]
#[validate(authorize(PrintImagePolicy::manage))]
#[derive(schemars::JsonSchema)]
pub struct OrphanDeletion {
    #[validate(required, min_items(1), max_items(10000))]
    #[schemars(length(min = 1, max = 10000))]
    pub images: Vec<OrphanImage>,
}

#[laravel::input]
#[derive(schemars::JsonSchema)]
pub struct OrphanImage {
    pub visibility: Visibility,
    #[validate(required, max_length(1024))]
    #[schemars(length(min = 1, max = 1024))]
    pub path: String,
}

pub async fn index(user: Authenticated<User>) -> laravel::Result<Page> {
    user.authorize(PrintImagePolicy::manage, ()).await?;

    let orphans = orphans::list().await?;

    head::merge(Head::new().title("Orphaned images"));

    Ok(inertia::render("Admin/OrphanImages/Index", props! { orphans }))
}

/// Deletes those of the named images that are still orphans; the rest is kept and counted.
pub async fn destroy(Valid(input): Valid<OrphanDeletion>) -> laravel::Result<Redirect> {
    let locations = input
        .images
        .into_iter()
        .map(|image| Location {
            visibility: image.visibility,
            path: image.path,
        })
        .collect();
    let deletion = orphans::delete(locations).await?;

    let toast = match deletion.kept.len() {
        0 => format!("{} images were deleted.", deletion.deleted.len()),
        kept => format!(
            "{} images were deleted, {kept} were kept because they are in use again or gone.",
            deletion.deleted.len()
        ),
    };
    inertia::flash("toast", toast)?;

    Ok(Redirect::back())
}
