use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    // `llm` names the fal.ai model a prompt generates with (`ImageModel`); until now it was free text
    // nobody read, so every value outside the list becomes the former fixed model. The slot
    // variants' column was never read and goes.
    tx.query(
        "UPDATE prompts SET llm = 'fal-ai/nano-banana-2/edit'
            WHERE llm IS NULL OR llm NOT IN ('fal-ai/nano-banana-2/edit', 'openai/gpt-image-2.6/sunburst/edit');
        ALTER TABLE prompts
            ALTER COLUMN llm SET NOT NULL,
            ALTER COLUMN llm SET DEFAULT 'fal-ai/nano-banana-2/edit',
            ADD CONSTRAINT prompts_llm_check
                CHECK (llm IN ('fal-ai/nano-banana-2/edit', 'openai/gpt-image-2.6/sunburst/edit'));
        ALTER TABLE prompt_slot_variants DROP COLUMN llm",
    )
    .unprepared()
    .await?;

    Ok(())
}
