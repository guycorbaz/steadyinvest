// The band of the new data names the newest year new to the study, or says that only revised
// figures wait; the judgments are unchanged in both (E04-REQ-67).
import { expect, test } from 'vitest';
import type { NewData } from '../../src/lib/commands';
import { bandText, shownValue } from '../../src/lib/newData';
import { useLanguage, useNumberFormat } from '../../src/lib/text.svelte';

const revised: NewData = {
	year: null,
	lines: [
		{
			kind: 'sales',
			year: 2024,
			new_year: false,
			fact: '00000000-0000-0000-0000-000000000001',
			waiting: { value: '1340', currency: 'CHF' },
			in_use: { value: '1330', currency: 'CHF' }
		}
	]
};

test('revised figures alone are said as such, a new year by its year', () => {
	useLanguage('en');
	expect(bandText(revised)).toBe('Revised figures are available. Your judgments are unchanged.');
	expect(bandText({ ...revised, year: 2026 })).toBe(
		'2026 results are available. Your judgments are unchanged.'
	);
	useLanguage('fr');
	expect(bandText(revised)).toBe(
		'Des chiffres révisés sont disponibles. Vos jugements sont inchangés.'
	);
	expect(bandText({ ...revised, year: 2026 })).toBe(
		'Les résultats 2026 sont disponibles. Vos jugements sont inchangés.'
	);
});

test('a value has its currency, and a new figure a dash', () => {
	useLanguage('en');
	useNumberFormat('apostrophe');
	expect(shownValue({ value: '11800', currency: 'CHF' })).toBe("11'800 CHF");
	expect(shownValue(null)).toBe('—');
});
