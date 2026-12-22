// Epic 5, story 4 — the order of the holdings (E05-REQ-55): by weight, highest first, each column
// sortable as on the studies list. The values come from the server; only their order is tested.
import { expect, test } from 'vitest';
import type { Holding } from '../../src/lib/commands.ts';
import {
	DEFAULT_HOLDING_SORT,
	closeTypedText,
	nextHoldingSort,
	readHoldingSort,
	sortedHoldings,
	zonePriceText
} from '../../src/lib/holdings.ts';
import { t, useLanguage } from '../../src/lib/text.svelte';

function holding(symbol: string, values: Partial<Holding> = {}): Holding {
	return {
		symbol,
		company: null,
		quote_currency: 'CHF',
		quantity: '10',
		average: '100.00',
		cost: '1000.00',
		cost_chf: '1000.00',
		dividends_chf: null,
		accounts: [],
		open_splits: [],
		close: null,
		rate: null,
		value: null,
		value_chf: null,
		gain: null,
		gain_kind: null,
		gain_chf: null,
		gain_chf_kind: null,
		weight: null,
		provisional: null,
		validated: false,
		zone: null,
		zone_price: null,
		stop: null,
		...values
	};
}

const symbols = (lines: Holding[]) => lines.map((h) => h.symbol);

test('E05-REQ-55 — by weight, highest first, a holding without a value last', () => {
	const lines = [
		holding('A.SW', { weight: '9.5' }),
		holding('B.SW'),
		holding('C.SW', { weight: '40.0' }),
		holding('D.SW', { weight: '10.0' })
	];
	expect(symbols(sortedHoldings(lines, DEFAULT_HOLDING_SORT, 'en'))).toEqual(['C.SW', 'D.SW', 'A.SW', 'B.SW']);
	// Ascending, the holding without a value stays last.
	const up = { column: 'weight', direction: 'ascending' } as const;
	expect(symbols(sortedHoldings(lines, up, 'en'))).toEqual(['A.SW', 'D.SW', 'C.SW', 'B.SW']);
});

test('E05-REQ-55 — a gain sorts by its value, a loss below zero; a symbol A to Z', () => {
	const lines = [
		holding('B.SW', { gain_chf: '-360.00' }),
		holding('A.SW', { gain_chf: '20.00' }),
		holding('C.SW', { gain_chf: '0.00' })
	];
	const byGain = nextHoldingSort(DEFAULT_HOLDING_SORT, 'gain_chf');
	expect(byGain).toEqual({ column: 'gain_chf', direction: 'descending' });
	expect(symbols(sortedHoldings(lines, byGain, 'en'))).toEqual(['A.SW', 'C.SW', 'B.SW']);
	const bySymbol = nextHoldingSort(byGain, 'symbol');
	expect(bySymbol).toEqual({ column: 'symbol', direction: 'ascending' });
	expect(symbols(sortedHoldings(lines, bySymbol, 'en'))).toEqual(['A.SW', 'B.SW', 'C.SW']);
	expect(nextHoldingSort(bySymbol, 'symbol').direction).toBe('descending');
});

test('the zones sort along the forecast range; a sort read back from the session', () => {
	const zone = (position: 'buy' | 'sell') => ({ position, provisional: false, split_waiting: false });
	const lines = [holding('S.SW', { zone: zone('sell') }), holding('N.SW'), holding('B.SW', { zone: zone('buy') })];
	const byZone = nextHoldingSort(DEFAULT_HOLDING_SORT, 'zone');
	expect(symbols(sortedHoldings(lines, byZone, 'en'))).toEqual(['B.SW', 'S.SW', 'N.SW']);
	expect(readHoldingSort(JSON.stringify(byZone))).toEqual(byZone);
	expect(readHoldingSort('{"column":"nothing","direction":"ascending"}')).toEqual(DEFAULT_HOLDING_SORT);
	expect(readHoldingSort(null)).toEqual(DEFAULT_HOLDING_SORT);
});

test('story 6 — the stops sort by their distance from the close, nearest first; none last', () => {
	const stop = (distance: string) => ({
		percentage: '15',
		since: '2027-03-14',
		changed_on: null,
		highest: null,
		level: null,
		close: null,
		distance,
		fall_chf: null,
		reached: false,
		provisional: false
	});
	const lines = [holding('F.SW', { stop: stop('15.0') }), holding('N.SW'), holding('R.SW', { stop: stop('-1.1') })];
	const byStop = nextHoldingSort(DEFAULT_HOLDING_SORT, 'stop');
	expect(byStop).toEqual({ column: 'stop', direction: 'ascending' });
	expect(symbols(sortedHoldings(lines, byStop, 'en'))).toEqual(['R.SW', 'F.SW', 'N.SW']);
});

test('a typed price names its author, or says « typed by hand » when the author is unknown', () => {
	useLanguage('fr');
	expect(closeTypedText('Bob')).toBe('saisi par Bob, pas encore de clôture du fournisseur');
	expect(closeTypedText('')).toBe('saisi à la main, pas encore de clôture du fournisseur');
	const at = (typed_by: string | null) => zonePriceText(holding('A.SW', { zone_price: { session: '2027-03-14', typed_by } }));
	expect(at('')).toBe('au cours saisi à la main le 14.03.2027');
	expect(at('Bob')).toBe('au cours saisi par Bob le 14.03.2027');
	expect(at(null)).toBe('à la clôture du 14.03.2027');
	expect(zonePriceText(holding('A.SW'))).toBeNull();
	useLanguage('en');
	expect(closeTypedText('')).toBe('typed by hand, no close of the provider yet');
});

test('a holding left out by a split says it has no value, never that its value is provisional', () => {
	for (const language of ['en', 'fr'] as const) {
		useLanguage(language);
		for (const key of [
			'portfolio-provisional-split-waiting',
			'portfolio-provisional-split-not-applied',
			'portfolio-incomplete-split-waiting',
			'portfolio-incomplete-split-not-applied',
			'help-portfolio-incomplete',
			'glossary-incomplete-total-text'
		]) {
			expect(t(key, { symbol: 'A.SW' })).not.toMatch(/provis/i);
		}
	}
	useLanguage('en');
	expect(t('portfolio-provisional-split-waiting')).toBe('A split waits for confirmation: no value, gain or weight while it waits.');
});
