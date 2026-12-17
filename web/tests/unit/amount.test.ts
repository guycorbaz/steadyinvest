// Exact decimals keep every digit and take the separators of the reader's language.
import { expect, test } from 'vitest';
import { amount, useLanguage } from '../../src/lib/text.svelte';

test('an amount keeps its digits and takes the separators of the language', () => {
	useLanguage('en');
	expect(amount('84.50')).toBe('84.50');
	expect(amount('1234567.125')).toBe('1,234,567.125');
	expect(amount('-1000')).toBe('-1,000');
	useLanguage('fr');
	expect(amount('84.50')).toBe('84,50');
	// The group separator of fr-CH differs between versions of ICU: the one of this machine.
	const group = new Intl.NumberFormat('fr-CH').formatToParts(1000).find((p) => p.type === 'group');
	expect(amount('12345.6')).toBe(`12${group?.value}345,6`);
});
