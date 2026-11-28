import { Api } from './api';
import { store } from './store.svelte';

export async function createServer(name: string): Promise<void> {
  const api = new Api(store.base, store.token);
  try {
    await api.createServer(name);
    await store.refresh();
  } catch (e) {
    store.error = e instanceof Error ? e.message : '';
  }
}
