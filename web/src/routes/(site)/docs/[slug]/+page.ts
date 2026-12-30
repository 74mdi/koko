import { error } from '@sveltejs/kit';
import { order, render, titles } from '$lib/docs';

export const entries = () => order.map((slug) => ({ slug }));

/// The slug is a string in the route; saying so here is what the generated types expect and what tsc was asking
/// for - the web client had no check of its own until today, so this had never been reported.
export function load({ params }: { params: { slug: string } }) {
  const html = render(params.slug);
  if (html === undefined) error(404, 'Not found');
  return { html, title: titles[params.slug], slug: params.slug };
}
