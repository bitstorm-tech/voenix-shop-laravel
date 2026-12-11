use std::collections::HashSet;

use laravel::prelude::*;
use laravel::stream::TryStreamExt;
use laravel::time::Timestamp;
use serde::Serialize;

use super::{Format, Visibility, is_safe_path};
use crate::models::{
    ArticleSubcategory, CartItem, MugVariant, OrderItem, PrintImage, Prompt, SpodArticle, SpodImage, SpodImageRole,
};
use crate::support::logging::error_details;

/// Keeps a pre-upload whose form is still open, a print image whose editor is still open, and a
/// running SPOD sync out of the list.
const MINIMUM_AGE_DAYS: i64 = 7;

/// One original: `path` is relative to the root of its disk.
#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize)]
pub struct Location {
    pub visibility: Visibility,
    pub path: String,
}

#[derive(Debug, Serialize)]
pub struct Orphan {
    #[serde(flatten)]
    pub location: Location,
    pub size: u64,
    pub modified_at: Timestamp,
}

#[derive(Debug, Default, Serialize)]
pub struct Deletion {
    pub deleted: Vec<Location>,
    pub kept: Vec<Location>,
}

/// Every image file nothing refers to and that is at least a week old, oldest first. The whole
/// public disk is scanned, so a file in a folder no model owns is an orphan too; of the private
/// disk only the print images. Symbolic links and temporary files are never listed.
pub async fn list() -> laravel::Result<Vec<Orphan>> {
    let referenced = referenced().await?;
    let oldest = (laravel::now() - MINIMUM_AGE_DAYS.days()).timestamp();
    let mut orphans = Vec::new();
    for (visibility, folder, recursive) in [
        (Visibility::Public, "", true),
        (Visibility::Private, PrintImage::FOLDER, false),
    ] {
        let disk = visibility.disk()?;
        let paths: Vec<String> = if recursive {
            disk.all_files(folder)
        } else {
            disk.files(folder)
        }
        .try_collect()
        .await?;
        for path in paths {
            let location = Location { visibility, path };
            if !is_listable(&location.path) || referenced.contains(&location) {
                continue;
            }
            let metadata = disk.metadata(&location.path).await?;
            let modified_at = Timestamp::try_from(metadata.last_modified.unwrap_or(std::time::UNIX_EPOCH))?;
            if modified_at <= oldest {
                orphans.push(Orphan {
                    location,
                    size: metadata.size,
                    modified_at,
                });
            }
        }
    }
    orphans.sort_by_key(|orphan| orphan.modified_at);

    Ok(orphans)
}

/// Deletes those of `locations` that are orphans right now, a print image's row first. A row a
/// line took in the meantime keeps its file.
pub async fn delete(locations: Vec<Location>) -> laravel::Result<Deletion> {
    let orphans: HashSet<Location> = list().await?.into_iter().map(|orphan| orphan.location).collect();
    let mut deletion = Deletion::default();
    for location in locations {
        if orphans.contains(&location) && release(&location).await {
            super::delete(location.visibility, &location.path).await?;
            deletion.deleted.push(location);
        } else {
            deletion.kept.push(location);
        }
    }

    Ok(deletion)
}

async fn release(location: &Location) -> bool {
    if location.visibility == Visibility::Public {
        return true;
    }
    let filename = location.path.rsplit('/').next().unwrap_or_default();
    match PrintImage::query()
        .filter(PrintImage::filename.eq(filename))
        .delete()
        .await
    {
        Ok(_) => true,
        Err(error) => {
            tracing::warn!(
                error = error_details(&error),
                filename,
                "a print image is in use again and was kept"
            );
            false
        }
    }
}

fn is_listable(path: &str) -> bool {
    is_safe_path(path) && Format::of_path(path).is_some()
}

async fn referenced() -> laravel::Result<HashSet<Location>> {
    let public = |folder: &str, filename: String| Location {
        visibility: Visibility::Public,
        path: format!("{folder}/{filename}"),
    };
    let mut referenced = HashSet::new();

    for filename in ArticleSubcategory::query()
        .filter(ArticleSubcategory::example_image_filename.is_not_null())
        .pluck(ArticleSubcategory::example_image_filename)
        .await?
        .into_iter()
        .flatten()
    {
        referenced.insert(public(ArticleSubcategory::EXAMPLE_IMAGE_FOLDER, filename));
    }
    for filename in MugVariant::query()
        .filter(MugVariant::example_image_filename.is_not_null())
        .pluck(MugVariant::example_image_filename)
        .await?
        .into_iter()
        .flatten()
    {
        referenced.insert(public(MugVariant::EXAMPLE_IMAGE_FOLDER, filename));
    }
    for filename in Prompt::query()
        .filter(Prompt::example_image_filename.is_not_null())
        .pluck(Prompt::example_image_filename)
        .await?
        .into_iter()
        .flatten()
    {
        referenced.insert(public(Prompt::EXAMPLE_IMAGE_FOLDER, filename));
    }
    for filename in SpodArticle::query()
        .filter(SpodArticle::size_chart_image_filename.is_not_null())
        .pluck(SpodArticle::size_chart_image_filename)
        .await?
        .into_iter()
        .flatten()
    {
        referenced.insert(public(SpodArticle::SIZE_CHART_FOLDER, filename));
    }
    for image in SpodImage::query().get().await? {
        let folder = match image.role {
            SpodImageRole::Listing => SpodArticle::LISTING_IMAGE_FOLDER,
            SpodImageRole::Mockup => SpodArticle::MOCKUP_FOLDER,
        };
        referenced.insert(public(folder, image.filename));
    }

    let used = CartItem::query()
        .pluck(CartItem::print_image_id)
        .await?
        .into_iter()
        .chain(OrderItem::query().pluck(OrderItem::print_image_id).await?)
        .collect::<HashSet<_>>();
    for filename in PrintImage::query()
        .filter(PrintImage::id.is_in(used))
        .pluck(PrintImage::filename)
        .await?
    {
        referenced.insert(Location {
            visibility: Visibility::Private,
            path: format!("{}/{filename}", PrintImage::FOLDER),
        });
    }

    Ok(referenced)
}
