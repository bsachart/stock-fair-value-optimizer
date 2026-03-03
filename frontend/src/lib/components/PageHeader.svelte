<script lang="ts">
  let {
    title,
    description = '',
  }: {
    title: string;
    description?: string;
  } = $props();
</script>

<div class="flex flex-col gap-1.5 mb-8">
  <h1 class="text-3xl md:text-4xl font-extrabold tracking-tight">{title}</h1>
  {#if description}
    <p class="text-base text-muted-foreground max-w-2xl leading-relaxed">
      {description}
    </p>
  {/if}
</div>
