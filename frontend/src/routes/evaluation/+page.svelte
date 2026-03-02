<script lang="ts">
  import EvaluationDashboard from '$lib/components/EvaluationDashboard.svelte';
</script>

<div class="container mx-auto py-10 space-y-8">
  <div class="flex flex-col gap-4">
    <h1 class="text-4xl font-bold tracking-tight">Model Evaluation</h1>
    <p class="text-muted-foreground">
      Analyze the predictive accuracy of various LLMs against actual market
      performance.
    </p>
  </div>

  <EvaluationDashboard />
</div>
