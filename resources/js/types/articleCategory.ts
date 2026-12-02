export interface ArticleCategory {
    id: number;
    name: string;
    description: string | null;
    position: number;
    active: boolean;
}

export interface ArticleSubcategory {
    id: number;
    article_category_id: number;
    name: string;
    description: string | null;
    example_image_filename: string | null;
    position: number;
    active: boolean;
}
