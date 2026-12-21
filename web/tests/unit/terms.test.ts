// Story 3.12 (E03-REQ-163) — the markup of an abbreviation: its title, and its full form for screen
// readers after a space (Svelte removes the whitespace at the start of a tag: the space must survive).
import { render } from 'svelte/server';
import { expect, test } from 'vitest';
import Terms from '../../src/lib/Terms.svelte';
import Section from './fixtures/Section.svelte';
import { useLanguage } from '../../src/lib/text.svelte.ts';

test('an abbreviation carries its title and its full form after a space', () => {
	useLanguage('fr');
	const { body } = render(Terms, { props: { text: 'C/B moyen · (c) plus bas' } });
	const text = body.replace(/<!--[^>]*-->/g, '');
	expect(text).toContain('<abbr title="cours ÷ bénéfice par action" data-abbr="">C/B</abbr>');
	expect(text).toContain('<span class="sr-only"> (cours ÷ bénéfice par action)</span> moyen');
	// An option keeps its title only: the words after it name it.
	expect(text).toContain('data-abbr="">(c)</abbr> plus bas');
	expect(text.replace(/<[^>]+>/g, '')).toBe('C/B (cours ÷ bénéfice par action) moyen · (c) plus bas');
});

test('in a section, the full form is spoken at the first occurrence only, and never with speak off', () => {
	useLanguage('fr');
	const { body } = render(Section);
	const paragraphs = [...body.replace(/<!--[^>]*-->/g, '').matchAll(/<p>(.*?)<\/p>/g)].map((m) => m[1]!);
	const strip = (html: string) => html.replace(/<[^>]+>/g, '');
	expect(paragraphs.map(strip)).toEqual([
		'C/B (cours ÷ bénéfice par action) moyen · C/B actuel',
		'C/B haut',
		'C · BPA'
	]);
	// The title stays on each, for the pointer.
	expect(paragraphs[1]).toContain('title="cours ÷ bénéfice par action"');
	expect(paragraphs[2]).toContain('title="bénéfice par action"');
});
