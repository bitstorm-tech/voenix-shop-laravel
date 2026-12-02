import type { CalculatedPrice } from '@/types/price';
import type { PromptCategory, PromptSubcategory } from '@/types/promptCategory';
import type { PromptSlotVariant } from '@/types/promptSlot';

export interface Prompt {
    id: number;
    position: number;
    title: string;
    prompt_text: string;
    prompt_category_id: number;
    prompt_subcategory_id: number | null;
    example_image_filename: string | null;
    price_id: number | null;
    llm: string | null;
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
