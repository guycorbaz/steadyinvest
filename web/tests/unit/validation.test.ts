// The words of the validation (E03-REQ-91, 101, 103 to 105): the panel groups what blocks it, the
// state says who validated and when, the band names the zone, the criteria and the method, and
// the comparison gives both sides; criteria are facts, zones are names.
import { expect, test } from 'vitest';
import type { Blocker, ComparedRow, Study } from '../../src/lib/commands';
import { useLanguage, useNumberFormat } from '../../src/lib/text.svelte';
import {
	bandText,
	blockerItems,
	criterionName,
	criterionText,
	reasonsText,
	rowName,
	rowValue,
	splitText,
	stateText
} from '../../src/lib/verdict';

// Noon UTC: the same day in every time zone the tests run in.
const AT = '2026-12-18T12:00:00Z';

function study(state: Study['state'], differences: string[] = []): Study {
	return {
		state,
		validation:
			state === 'draft' ? null : { by: 'Anna', at: AT, revision: 9, differences, rows: [] },
		revision: { number: 12, author: 'Ben', at: AT }
	} as unknown as Study;
}

test('the state says who validated and when, and once changed who changed it last', () => {
	useLanguage('en');
	expect(stateText(study('draft'))).toBe('Draft, never validated');
	expect(stateText(study('validated'))).toBe('Validated by Anna on 18.12.2026');
	expect(stateText(study('changed'))).toBe(
		'Validated by Anna on 18.12.2026, latest revision by Ben on 18.12.2026'
	);
	useLanguage('fr');
	expect(stateText(study('validated'))).toBe('Validée par Anna le 18.12.2026');
});

test('the band names the zone, each criterion and the method, and nothing for small changes', () => {
	useLanguage('en');
	expect(bandText(study('validated'))).toBeNull();
	expect(bandText(study('draft'))).toBeNull();
	expect(bandText(study('validated', ['zone', 'low_zone', 'method']))).toBe(
		'Since the validation of 18.12.2026: the zone changed, the criterion “Price in the buy zone” ' +
			'changed, the method version changed.'
	);
});

test('the four criteria are named and stated as facts', () => {
	useLanguage('fr');
	expect(criterionName('ratio')).toBe("Hausse/baisse d'au moins 3");
	expect(criterionName('relative_value')).toBe('Valeur relative sous son plafond');
	expect(criterionName('low_zone')).toBe("Cours dans la zone d'achat");
	expect(criterionName('appreciation')).toBe("Plus-value d'au moins le double");
	expect(criterionText('met')).toBe('rempli');
	expect(criterionText('withheld')).toBe(
		'non indiqué : le cours est hors de la fourchette prévue'
	);
});

test('each row of the comparison gives both sides in words', () => {
	useLanguage('en');
	useNumberFormat('apostrophe');
	const rows: ComparedRow[] = [
		{ key: 'position', validated: 'hold', present: 'buy', differs: true },
		{ key: 'ratio', validated: { kind: 'ratio', value: '2.0' }, present: { kind: 'unbounded' }, differs: true },
		{ key: 'total_return', validated: '1234.5', present: null, differs: true },
		{ key: 'forecast_high', validated: '200.00', present: '200.00', differs: false },
		{ key: 'criterion_appreciation', validated: 'met', present: 'unmet', differs: true },
		{ key: 'method', validated: 'ssg-1.3.0', present: 'ssg-1.3.0', differs: false },
		// The present figures do not calculate together: "—" beside the validated value.
		{ key: 'criterion_ratio', validated: 'unmet', present: null, differs: true }
	];
	expect(rows.map((r) => [rowName(r.key), rowValue(r, 'validated'), rowValue(r, 'present')])).toEqual([
		['Zone', 'Hold zone', 'Buy zone'],
		['Upside/downside', '2.0', '∞'],
		['Projected return a year', "1'234.5 %", '—'],
		['Forecast high price', '200.00', '200.00'],
		['Appreciation at least double', 'met', 'not met'],
		['Method version', 'ssg-1.3.0', 'ssg-1.3.0'],
		['Upside/downside at least 3', 'not met', '—']
	]);
});

test('the panel counts the figures of each kind and names each judgment, each with its place', () => {
	useLanguage('en');
	const blockers: Blocker[] = [
		{ kind: 'to_review', figure: 'eps', year: 2021 },
		{ kind: 'to_review', figure: 'sales', year: 2023 },
		{ kind: 'unchecked', figure: 'eps', year: 2024 },
		{ kind: 'to_review', figure: 'low_price', year: 2024 },
		{ kind: 'proposed', field: 'estimated_high_eps' },
		{ kind: 'empty_judgment', field: 'judged_avg_low_pe' },
		{ kind: 'rationale' },
		{ kind: 'stale_price' }
	];
	const items = blockerItems(blockers, (field) => `«${field}»`);
	expect(items.map((i) => i.text)).toEqual([
		'Figures to review: 3',
		'Figures not checked: 1',
		'Proposed value used: «projected_eps_growth_pct» (gives «estimated_high_eps»)',
		'Judgment empty: «judged_avg_low_pe»',
		'Rationale empty',
		'Price older than 7 days: refresh it or type it'
	]);
	// Each item leads to the first of its places.
	expect(items[0]?.place).toEqual({ kind: 'to_review', figure: 'eps', year: 2021 });
	expect(blockerItems([], String)).toEqual([]);
	expect(blockerItems([{ kind: 'already_validated' }], String)[0]?.text).toBe(
		'Already validated, nothing changed since'
	);
});

test('a split is named in the number format of the member, with what it suspends', () => {
	const shares = { date: '2027-03-14', new_shares: '1.036', old_shares: '1' };
	const split: Blocker = { kind: 'waiting_split', ...shares };
	const open = {
		id: 'x',
		symbol: 'ABBN.SW',
		study: null,
		in_use: false,
		keeps: false,
		...shares
	};
	useLanguage('en');
	expect(blockerItems([split, { kind: 'already_validated' }], String).map((i) => i.text)).toEqual([
		'Split 1.036:1 of 14.03.2027 awaiting a decision',
		'Already validated, nothing changed since'
	]);
	expect(reasonsText(['waiting_split'])).toBe('a split awaits a decision');
	expect(splitText({ ...open, state: 'announced' })).toBe(
		'Split 1.036:1 of 14.03.2027 announced. Nothing is suspended before that day.'
	);
	useLanguage('fr');
	useNumberFormat('space');
	expect(blockerItems([split], String)[0]?.text).toBe(
		'Split 1,036:1 du 14.03.2027 en attente de décision'
	);
	expect(splitText({ ...open, state: 'waiting' })).toBe(
		'Split 1,036:1 du 14.03.2027 en attente de décision. Alertes de cours suspendues.'
	);
	expect(splitText({ ...open, state: 'unlisted' })).toBe(
		'Split 1,036:1 du 14.03.2027 retiré de la liste du fournisseur, en attente de décision. Alertes de cours suspendues.'
	);
	useNumberFormat('apostrophe');
});

test('a review of new data blocks, hatches the verdict and the band names the data waiting', () => {
	useLanguage('en');
	expect(blockerItems([{ kind: 'review' }], String)[0]?.text).toBe('Review of new data');
	expect(reasonsText(['review', 'to_review'])).toBe('new data under review · figures not checked');
	const waiting = (year: number | null) =>
		({ ...study('validated', ['new_data']), new_data: { year, lines: [] } }) as Study;
	expect(bandText(waiting(2026))).toBe('Since the validation of 18.12.2026: 2026 results wait.');
	expect(bandText(waiting(null))).toBe('Since the validation of 18.12.2026: revised figures wait.');
	useLanguage('fr');
	expect(blockerItems([{ kind: 'review' }], String)[0]?.text).toBe('Examen des nouvelles données');
	expect(reasonsText(['review'])).toBe("nouvelles données en cours d'examen");
	expect(bandText(waiting(2026))).toBe(
		'Depuis la validation du 18.12.2026 : les résultats 2026 attendent.'
	);
});
