import type { PageLoad } from './$types';
import type { PromptsResponse } from '$lib/types';

const API_BASE = 'http://localhost:8000/api';

export const load: PageLoad = async ({ depends, fetch }) => {
  depends('api:prompts');
  const resp = await fetch(`${API_BASE}/prompts`);
  const response: PromptsResponse = await resp.json();
  return {
    prompts: response.prompts,
  };
};
