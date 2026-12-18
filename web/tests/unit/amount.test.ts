// Exact decimals keep every digit and take the separators of the member's number format
// (E03-REQ-29), whatever the language.
import { expect, test } from 'vitest';
import {
	amount,
	amountIn,
	shortDay,
	useLanguage,
	useNumberFormat
} from '../../src/lib/text.svelte';

test('an amount keeps its digits and takes the separators of the number format', () => {
	useLanguage('fr');
	useNumberFormat('apostrophe');
	expect(amount('84.50')).toBe('84.50');
	expect(amount('1234567.125')).toBe("1'234'567.125");
	expect(amount('-1000')).toBe("-1'000");
	useNumberFormat('comma');
	expect(amount('1234.56')).toBe('1,234.56');
	useNumberFormat('space');
	expect(amount('1234.56')).toBe('1\u00a0234,56');
	expect(amount('12')).toBe('12');
	useLanguage('en');
	expect(amount('1234.56')).toBe('1\u00a0234,56');
	expect(amountIn('apostrophe', '999')).toBe('999');
});

test('a day is written dd.mm.yyyy', () => {
	expect(shortDay('2026-12-17')).toBe('17.12.2026');
});
