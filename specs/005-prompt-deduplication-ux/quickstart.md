# Phase 1: Quickstart - Prompt Deduplication & UI

## Testing the Changes

The prompt editor has been refactored into a full-screen or dialog-based UI using Shadcn components to give prompt engineers more real estate when evaluating configurations. The backend enforces prompt deduplication prior to writing to the SQLite database.

1. **Verify Backend Uniqueness**
   - Start the backend via `uvicorn app:app --reload`
   - Navigate to the frontend on http://localhost:5173/prompts
   - Attempt to create a prompt identical to the "Default Quant"
   - You should receive an error from the backend instead of successfully inserting the prompt
2. **Verify Expanded UI Workflow**
   - Open the "New Prompt" interface. It should now appear as a large centered Dialog or full-length Sheet rather than a cramped card.
   - Enter a paragraph or two of text without feeling a strong need to vigorously scroll.
3. **Verify Conflict UX Edge Case**
   - Save a duplicate prompt
   - The conflict error shown in the toast should highlight or guide you to the original existing prompt, rather than just rejecting the save blindly.
