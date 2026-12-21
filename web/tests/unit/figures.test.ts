// E03-REQ-133, 138, 141 — the words of a suspicious figure and of a figure typed by hand, in both
// languages and in the member's number format.
import { expect, test } from 'vitest';
import { suspiciousText, typedItem } from '../../src/lib/figures';
import { useLanguage, useNumberFormat } from '../../src/lib/text.svelte';

const strip = (text: string) => text.replace(/[\u2068\u2069]/g, '');

test('a suspicious figure says why, with the sign of its change', () => {
	useLanguage('en');
	useNumberFormat('apostrophe');
	expect(strip(suspiciousText('sales', 2009, { reason: 'change', from: 2008, change: '-55.0' }))).toBe(
		'Sales 2009: −55.0 % from 2008'
	);
	expect(strip(suspiciousText('eps', 2022, { reason: 'change', from: 2021, change: '1234.5' }))).toBe(
		"Earnings per share 2022: +1'234.5 % from 2021"
	);
	expect(strip(suspiciousText('eps', 2020, { reason: 'sign_change', from: 2019 }))).toBe(
		'Earnings per share 2020: the sign changed from 2019'
	);
	expect(strip(suspiciousText('eps', 2021, { reason: 'missing', before: 2020, after: 2022 }))).toBe(
		'Earnings per share 2021: missing between 2020 and 2022'
	);
	expect(strip(suspiciousText('high_price', 2022, { reason: 'high_below_low' }))).toBe(
		'High price 2022: below the low of the year'
	);
	useLanguage('fr');
	useNumberFormat('space');
	expect(strip(suspiciousText('sales', 2009, { reason: 'change', from: 2008, change: '-55.0' }))).toBe(
		'Ventes 2009 : −55,0 % depuis 2008'
	);
	expect(strip(suspiciousText('sales', 2023, { reason: 'does_not_add_up' }))).toBe(
		"Ventes 2023 : les périodes intermédiaires ne s'additionnent pas à l'année"
	);
	useLanguage('en');
	useNumberFormat('apostrophe');
});

test('a figure typed by hand is named with its year and its author', () => {
	useLanguage('en');
	const at = '2026-12-21T10:00:00Z';
	expect(strip(typedItem({ figure: 'sales', year: 2019, author: 'Anna', at, outside: false }))).toBe(
		'Sales 2019 (Anna)'
	);
	// Outside the ten years: listed, said not used (review pass 2 of story 3.10).
	expect(strip(typedItem({ figure: 'sales', year: 2012, author: 'Anna', at, outside: true }))).toBe(
		'Sales 2012 (Anna), outside the ten years, not used'
	);
	useLanguage('fr');
	expect(strip(typedItem({ figure: 'sales', year: 2012, author: 'Anna', at, outside: true }))).toBe(
		'Ventes 2012 (Anna), hors des dix ans, non utilisé'
	);
	useLanguage('en');
});
