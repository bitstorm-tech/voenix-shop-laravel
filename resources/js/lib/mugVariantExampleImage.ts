import { type ImageWidth, publicImageUrl } from '@/lib/images';

export function mugVariantExampleImageUrl(filename: string, width: ImageWidth): string {
    return publicImageUrl(`mug-variant-example-images/${filename}`, width);
}
