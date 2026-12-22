// Epic 5, story 4 — the order of the holdings (E05-REQ-55): by weight, highest first, each column
// sortable as on the studies list. The values come from the server; only their order is tested.
import { expect, test } from 'vitest';
import type { Holding } from '../../src/lib/commands.ts';
import {
	DEFAULT_HOLDING_SORT,
	nextHoldingSort,
	readHoldingSort,
	sortedHoldings
} from '../../src/lib/holdings.ts';

function holding(symbol: string, values: Partial<Holding> = {}): Holding {
	return {
		symbol,
		company: null,
		quote_currency: 'CHF',
		quantity: '10',
		average: '100.00',
		cost: '1000.00',
		cost_chf: '1000.00',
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
