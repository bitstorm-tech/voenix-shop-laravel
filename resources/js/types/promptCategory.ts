export interface PromptCategory {
    id: number;
    name: string;
    position: number;
    active: boolean;
}

export interface PromptSubcategory {
    id: number;
    prompt_category_id: number;
    name: string;
    description: string | null;
    position: number;
    active: boolean;
}
