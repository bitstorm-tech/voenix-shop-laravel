import { type ImageWidth, publicImageUrl } from '@/lib/images';

export function promptExampleImageUrl(filename: string, width: ImageWidth): string {
    return publicImageUrl(`prompt-example-images/${filename}`, width);
}
