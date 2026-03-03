import { api } from '$lib/api';
import type { PageLoad } from './$types';

export const load: PageLoad = async ({ depends }) => {
  depends('api:prompts');
  const response = await api.listPrompts();
  return {
    prompts: response.prompts,
  };
};
