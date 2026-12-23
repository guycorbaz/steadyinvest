// Story 3.13 — the order of the studies list (E03-REQ-176 to 179) and the marker of the position in
// the forecast range (E03-REQ-186). The figures come from the server; only their order is tested.
import { expect, test } from 'vitest';
import type { StudyLine } from '../../src/lib/commands.ts';
import {
	DEFAULT_SORT,
	markerAt,
	nextSort,
	readSort,
	sideOf,
	sorted,
	type Column
} from '../../src/lib/studies.ts';

function line(symbol: string, values: Partial<StudyLine> = {}): StudyLine {
	return {
		id: symbol,
		symbol,
		company_name: null,
		state: 'draft',
		zone: null,
		ratio: null,
		return: null,
		eps_growth: null,
		range: null,
		provisional: null,
		split_waiting: null,
		price_date: null,
		price_stale: false,
		archived: null,
		validated_at: null,
		validated_by: null,
		editor: null,
		notes: 0,
		new_data: false,
		to_review: false,
		created_by: 'Anna',
		created_at: '2026-12-21T10:00:00Z',
		...values
	};
}

const text = (l: StudyLine, column: Column) =>
	column === 'ticker'
		? l.symbol
		: column === 'state'
			? (l.state ?? '')
			: (l.company_name ?? l.symbol);
const symbols = (lines: StudyLine[]) => lines.map((l) => l.symbol);

const LINES = [
	line('A.SW', {
		company_name: 'Émile SA',
		return: '8.5',
		range: '40.0',
		zone: 'hold'
	}),
	line('B.SW', { company_name: 'zeta AG', return: null }),
	line('C.SW', {
		company_name: 'Alpha AG',
		return: '12.1',
		range: '-6.7',
		zone: 'forecast_to_review'
	}),
	line('D.SW', {
		company_name: 'beta SA',
		return: '3.0',
		range: '133.3',
		zone: 'above_forecast_high'
	})
];

test('E03-REQ-177 — by default the highest total return first, a line without one last', () => {
	expect(DEFAULT_SORT).toEqual({ column: 'return', direction: 'descending' });
	expect(symbols(sorted(LINES, DEFAULT_SORT, 'fr', text))).toEqual([
		'C.SW',
		'A.SW',
		'D.SW',
		'B.SW'
	]);
	// Last in the other direction too.
	expect(symbols(sorted(LINES, { column: 'return', direction: 'ascending' }, 'fr', text))).toEqual([
		'D.SW',
		'A.SW',
		'C.SW',
		'B.SW'
	]);
});

test('E03-REQ-178 — company names in the order of the language, case and accents aside', () => {
	const order = sorted(LINES, { column: 'company', direction: 'ascending' }, 'fr', text);
	expect(order.map((l) => l.company_name)).toEqual(['Alpha AG', 'beta SA', 'Émile SA', 'zeta AG']);
	const back = sorted(LINES, { column: 'company', direction: 'descending' }, 'fr', text);
	expect(back.map((l) => l.company_name)).toEqual(['zeta AG', 'Émile SA', 'beta SA', 'Alpha AG']);
});

test('E03-REQ-186 — the position, low to high: below the forecast low first, none last', () => {
	expect(symbols(sorted(LINES, { column: 'range', direction: 'ascending' }, 'en', text))).toEqual([
		'C.SW',
		'A.SW',
		'D.SW',
		'B.SW'
	]);
	expect(markerAt('-6.7')).toBe(0);
	expect(markerAt('133.3')).toBe(100);
	expect(markerAt('25.0')).toBe(25);
});

test('E03-REQ-176, 179 — a header turns the order, and the session keeps a valid sort only', () => {
	expect(nextSort(DEFAULT_SORT, 'return')).toEqual({
		column: 'return',
		direction: 'ascending'
	});
	expect(nextSort(DEFAULT_SORT, 'company')).toEqual({
		column: 'company',
		direction: 'ascending'
	});
	expect(nextSort(DEFAULT_SORT, 'range')).toEqual({
		column: 'range',
		direction: 'ascending'
	});
	expect(nextSort(DEFAULT_SORT, 'ratio')).toEqual({
		column: 'ratio',
		direction: 'descending'
	});
	expect(readSort('{"column":"company","direction":"descending"}')).toEqual({
		column: 'company',
		direction: 'descending'
	});
	expect(readSort('{"column":"nothing","direction":"up"}')).toEqual(DEFAULT_SORT);
	expect(readSort('not json')).toEqual(DEFAULT_SORT);
	expect(readSort(null)).toEqual(DEFAULT_SORT);
});

test('An unbounded ratio stands above every number', () => {
	const ratios = [
		line('R1.SW', { ratio: { kind: 'ratio', value: '3.2' } }),
		line('R2.SW', { ratio: { kind: 'unbounded' } }),
		line('R3.SW', { ratio: { kind: 'unknown' } }),
		line('R4.SW', { ratio: { kind: 'ratio', value: '14.0' } })
	];
	expect(symbols(sorted(ratios, { column: 'ratio', direction: 'descending' }, 'en', text))).toEqual(
		['R2.SW', 'R4.SW', 'R1.SW', 'R3.SW']
	);
});

test('E03-REQ-186 — the bar and the zone agree at the ends, whatever the rounded percentage', () => {
	// 100.04 % is sent as 100.0 and -0.04 % as -0.0: only the zone of the server says the side.
	expect(sideOf('above_forecast_high')).toBe('above');
	expect(sideOf('forecast_to_review')).toBe('below');
	for (const inside of ['buy', 'hold', 'sell', null] as const) expect(sideOf(inside)).toBe('in');
});
