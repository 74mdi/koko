import { marked } from 'marked';

const files = import.meta.glob('../../docs/*.md', { query: '?raw', import: 'default', eager: true }) as Record<string, string>;

export const order = ['self-hosting', 'clients', 'free-hosting', 'build', 'configuration', 'api', 'faq', 'privacy'];
export const titles: Record<string, string> = { 'self-hosting': 'Self-hosting', clients: 'Clients', 'free-hosting': 'Free hosting', build: 'Build from source', configuration: 'Configuration', api: 'API', faq: 'FAQ', privacy: 'Privacy' };

/** Markdown comes from this repository at build time, never from users, so rendering it as HTML is safe. */
export function render(slug: string): string | undefined {
  const raw = files[`../../docs/${slug}.md`];
  return raw === undefined ? undefined : (marked.parse(raw, { async: false }) as string);
}
