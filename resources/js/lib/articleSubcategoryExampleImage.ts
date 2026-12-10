import { type ImageWidth, publicImageUrl } from '@/lib/images';

export function articleSubcategoryExampleImageUrl(filename: string, width: ImageWidth): string {
    return publicImageUrl(`article-subcategory-example-images/${filename}`, width);
}
