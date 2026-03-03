# Quickstart: UI/UX Polish

## Installation (Frontend Sub-Dependencies)

Our application requires additional Shadcn UI primitives to be extracted into `frontend/src/lib/components/ui`. During development of this feature, simply utilize the built-in Svelte add commands to introduce missing atomic components:

```bash
npx sv add skeleton
npx sv add dialog
npx sv add popover
npx sv add table
```

## Running the Interface

With the Svelte app running via `npm run dev --prefix frontend`, test the responsive navigation by resizing your browser horizontally. To see the skeleton loading states, execute predictions or perform an artificially delayed prompt update to observe Svelte `$state(true)` mutations binding to UI properties.

**Troubleshooting Tailwind Classes:**
If UI changes do not appear to trigger Tailwind utility reloads, execute inside `/frontend`:
`npm run check` and verify `app.css` points precisely to `.svelte` component outputs.
