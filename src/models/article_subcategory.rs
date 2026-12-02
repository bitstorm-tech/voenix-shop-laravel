use laravel::model::{BelongsTo, Faker, IntoCreate, create, factory, model, update};
use laravel::time::Timestamp;

use crate::models::ArticleCategory;

/// A subdivision of an article category, shown with its example image in the storefront menu.
/// `position` runs 1..n inside its category.
#[model]
pub struct ArticleSubcategory {
    pub id: i64,
    pub article_category_id: i64,
    pub name: String,
    pub description: Option<String>,
    pub example_image_filename: Option<String>,
    pub position: i32,
    pub active: bool,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub article_category: BelongsTo<ArticleCategory>,
}

impl ArticleSubcategory {
    /// The folder of the public disk the example images are stored in.
    pub const EXAMPLE_IMAGE_FOLDER: &str = "article-subcategory-example-images";

    pub async fn ordered_ids(article_category_id: i64) -> laravel::Result<Vec<i64>> {
        ArticleSubcategory::query()
            .filter(ArticleSubcategory::article_category_id.eq(article_category_id))
            .order_by(ArticleSubcategory::position)
            .order_by(ArticleSubcategory::id)
            .pluck(ArticleSubcategory::id)
            .await
    }

    /// Numbers the subcategories 1..n in the order of `ids`.
    pub async fn arrange(ids: Vec<i64>) -> laravel::Result<()> {
        for (position, id) in (1..).zip(ids) {
            update!(ArticleSubcategory::query()
                .filter(ArticleSubcategory::id.eq(id) & ArticleSubcategory::position.ne(position)) {
                position,
            })
            .await?;
        }

        Ok(())
    }
}

#[factory(ArticleSubcategory)]
pub struct ArticleSubcategoryFactory;

impl ArticleSubcategoryFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<ArticleSubcategory> {
        create!(ArticleSubcategory {
            article_category: ArticleCategory::factory(),
            name: fake.unique().word(),
            position: 1,
            active: true,
        })
    }
}
