import type { CalculatedPrice } from '@/types/price';
import type { PromptCategory, PromptSubcategory } from '@/types/promptCategory';
import type { PromptSlotVariant } from '@/types/promptSlot';

/** The fal.ai models a prompt can generate with, keyed by the model id stored in `llm`. */
export const IMAGE_MODEL_LABELS = {
    'fal-ai/nano-banana-2/edit': 'Nano Banana 2',
    'openai/gpt-image-2.6/sunburst/edit': 'GPT Image 2.6',
} as const;
export type ImageModel = keyof typeof IMAGE_MODEL_LABELS;
export const DEFAULT_IMAGE_MODEL: ImageModel = 'fal-ai/nano-banana-2/edit';

export interface Prompt {
    id: number;
    position: number;
    title: string;
    prompt_text: string;
    prompt_category_id: number;
    prompt_subcategory_id: number | null;
    example_image_filename: string | null;
    price_id: number | null;
    llm: ImageModel;
    active: boolean;
    archived: boolean;
}

export interface PromptListItem extends Prompt {
    prompt_category: PromptCategory;
    prompt_subcategory: PromptSubcategory | null;
    price: CalculatedPrice | null;
}

export interface EditablePrompt extends Prompt {
    prompt_slot_variants: PromptSlotVariant[];
}
