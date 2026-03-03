<script lang="ts">
  import EvaluationDashboard from '$lib/components/EvaluationDashboard.svelte';
  import PageHeader from '$lib/components/PageHeader.svelte';
</script>

<PageHeader
  title="Model Evaluation"
  description="Analyze the predictive accuracy of various LLMs against actual market performance."
/>

<EvaluationDashboard />
