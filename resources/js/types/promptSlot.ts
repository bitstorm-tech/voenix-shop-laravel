export interface PromptSlot {
    id: number;
    name: string;
    position: number;
}

export interface PromptSlotVariant {
    id: number;
    prompt_slot_id: number;
    name: string;
    prompt: string;
    description: string | null;
    llm: string | null;
}
