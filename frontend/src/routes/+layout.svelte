<script lang="ts">
  import '../app.css';
  import { ModeWatcher, toggleMode } from 'mode-watcher';
  import { Toaster } from '$lib/components/ui/sonner';
  import { Button } from '$lib/components/ui/button';
  import * as Sheet from '$lib/components/ui/sheet';
  import { goto } from '$app/navigation';
  import { page } from '$app/state';
  import {
    FileText,
    Play,
    BarChart3,
    MessageSquare,
    Moon,
    Sun,
    Menu,
  } from 'lucide-svelte';

  let { children } = $props();
  let mobileOpen = $state(false);

  const navItems = [
    { href: '/', label: 'Filings', icon: FileText, match: '/' },
    {
      href: '/predictions',
      label: 'Predictions',
      icon: Play,
      match: '/predictions',
    },
    {
      href: '/evaluation',
      label: 'Evaluation',
      icon: BarChart3,
      match: '/evaluation',
    },
    {
      href: '/prompts',
      label: 'Prompts',
      icon: MessageSquare,
      match: '/prompts',
    },
  ];

  function isActive(match: string): boolean {
    if (match === '/') return page.url.pathname === '/';
    return page.url.pathname.startsWith(match);
  }

  function navigate(href: string) {
    goto(href);
    mobileOpen = false;
  }
</script>

<ModeWatcher />
<Toaster />

<div class="min-h-screen bg-background flex">
  <!-- Desktop Sidebar -->
  <aside
    class="hidden md:flex md:w-64 md:flex-col md:fixed md:inset-y-0 z-40 border-r bg-card"
  >
    <div class="flex h-16 items-center px-6 border-b">
      <a href="/" class="flex items-center gap-2.5 group">
        <div
          class="h-8 w-8 rounded-lg bg-primary flex items-center justify-center text-primary-foreground font-bold text-sm"
        >
          E
        </div>
        <span
          class="font-bold text-lg tracking-tight group-hover:text-primary transition-colors"
          >Earnings Eval</span
        >
      </a>
    </div>

    <nav class="flex-1 px-3 py-4 space-y-1">
      {#each navItems as item}
        <button
          onclick={() => navigate(item.href)}
          class="w-full flex items-center gap-3 px-3 py-2.5 rounded-lg text-sm font-medium transition-all duration-150 focus:outline-none
            {isActive(item.match)
            ? 'bg-primary/10 text-primary shadow-sm'
            : 'text-muted-foreground hover:bg-muted hover:text-foreground'}"
        >
          <item.icon class="h-4.5 w-4.5 shrink-0" />
          {item.label}
        </button>
      {/each}
    </nav>

    <div class="px-3 py-4 border-t">
      <button
        onclick={() => toggleMode()}
        class="w-full flex items-center gap-3 px-3 py-2.5 rounded-lg text-sm font-medium text-muted-foreground hover:bg-muted hover:text-foreground transition-colors focus:outline-none"
      >
        <Sun class="h-4.5 w-4.5 block dark:hidden" />
        <Moon class="h-4.5 w-4.5 hidden dark:block" />
        <span class="block dark:hidden">Dark Mode</span>
        <span class="hidden dark:block">Light Mode</span>
      </button>
    </div>
  </aside>

  <!-- Mobile Header -->
  <header
    class="md:hidden fixed top-0 inset-x-0 z-50 h-14 border-b bg-background/95 backdrop-blur-md flex items-center justify-between px-4"
  >
    <a href="/" class="flex items-center gap-2">
      <div
        class="h-7 w-7 rounded-md bg-primary flex items-center justify-center text-primary-foreground font-bold text-xs"
      >
        E
      </div>
      <span class="font-bold text-base tracking-tight">Earnings Eval</span>
    </a>

    <div class="flex items-center gap-2">
      <button
        onclick={() => toggleMode()}
        class="p-2 rounded-md hover:bg-muted transition-colors focus:outline-none"
      >
        <Sun class="h-4 w-4 block dark:hidden" />
        <Moon class="h-4 w-4 hidden dark:block" />
      </button>

      <Sheet.Root open={mobileOpen} onOpenChange={(v) => (mobileOpen = v)}>
        <Sheet.Trigger>
          {#snippet child({ props })}
            <button
              {...props}
              class="p-2 rounded-md hover:bg-muted transition-colors focus:outline-none"
            >
              <Menu class="h-5 w-5" />
            </button>
          {/snippet}
        </Sheet.Trigger>
        <Sheet.Content side="left">
          <Sheet.Title class="text-lg font-bold mb-4">Earnings Eval</Sheet.Title
          >
          <nav class="space-y-1">
            {#each navItems as item}
              <button
                onclick={() => navigate(item.href)}
                class="w-full flex items-center gap-3 px-3 py-2.5 rounded-lg text-sm font-medium transition-colors focus:outline-none
                  {isActive(item.match)
                  ? 'bg-primary/10 text-primary'
                  : 'text-muted-foreground hover:bg-muted hover:text-foreground'}"
              >
                <item.icon class="h-4.5 w-4.5 shrink-0" />
                {item.label}
              </button>
            {/each}
          </nav>
        </Sheet.Content>
      </Sheet.Root>
    </div>
  </header>

  <!-- Main Content -->
  <main class="flex-1 md:ml-64 min-h-screen">
    <div class="pt-14 md:pt-0">
      <div class="container max-w-7xl px-4 sm:px-6 lg:px-8 py-6 md:py-10">
        {@render children()}
      </div>
    </div>
  </main>
</div>
