<script lang="ts">
  import '../app.css';
  import { ModeWatcher } from 'mode-watcher';
  import { Toaster } from '$lib/components/ui/sonner';
  import { Separator } from '$lib/components/ui/separator';
  import * as Tabs from '$lib/components/ui/tabs';
  import { goto } from '$app/navigation';
  import { page } from '$app/state';

  let { children } = $props();

  const activeTab = $derived(
    page.url.pathname === '/'
      ? 'filings'
      : page.url.pathname.startsWith('/predictions')
        ? 'predictions'
        : page.url.pathname.startsWith('/evaluation')
          ? 'evaluation'
          : page.url.pathname.startsWith('/prompts')
            ? 'prompts'
            : 'filings',
  );

  function handleTabChange(value: string | undefined) {
    if (value === 'filings') goto('/');
    else if (value === 'predictions') goto('/predictions');
    else if (value === 'evaluation') goto('/evaluation');
    else if (value === 'prompts') goto('/prompts');
  }
</script>

<ModeWatcher />
<Toaster />

<div class="min-h-screen bg-background">
  <header
    class="sticky top-0 z-50 w-full border-b bg-background/95 backdrop-blur-md"
  >
    <div class="container flex h-16 items-center justify-between gap-4">
      <div class="flex items-center gap-8 flex-1">
        <a href="/" class="flex items-center space-x-2 shrink-0">
          <span class="inline-block font-bold text-xl tracking-tight"
            >Earnings Eval</span
          >
        </a>

        <Tabs.Root
          value={activeTab}
          onValueChange={handleTabChange}
          class="w-full max-w-lg"
        >
          <Tabs.List class="grid w-full grid-cols-4">
            <Tabs.Trigger value="filings">Filings</Tabs.Trigger>
            <Tabs.Trigger value="predictions">Predictions</Tabs.Trigger>
            <Tabs.Trigger value="evaluation">Evaluation</Tabs.Trigger>
            <Tabs.Trigger value="prompts">Prompts</Tabs.Trigger>
          </Tabs.List>
        </Tabs.Root>
      </div>

      <div class="flex items-center gap-4">
        <!-- Theme toggle could go here -->
      </div>
    </div>
  </header>

  <main class="py-6 md:py-10">
    {@render children()}
  </main>
</div>
