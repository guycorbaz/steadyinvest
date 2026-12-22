// Epic 5, story 4 — the order of the holdings of the Portfolio page (E05-REQ-55): by weight,
// highest first, and each column sortable as on the studies list. The values come from the server
// (E05-REQ-54); this file only orders the lines by them. No value is calculated here.
import type { Holding, Position } from './commands.ts';

/** The sortable columns, in the order of the table. */
export const HOLDING_COLUMNS = [
	'symbol',
	'company',
	'quantity',
	'average',
	'cost_chf',
	'close',
	'value_chf',
	'gain_chf',
	'weight',
	'zone'
] as const;
export type HoldingColumn = (typeof HOLDING_COLUMNS)[number];
export type Direction = 'ascending' | 'descending';
export type HoldingSort = { column: HoldingColumn; direction: Direction };

/** Without a sort chosen in the session: the weight, highest first (E05-REQ-55). */
export const DEFAULT_HOLDING_SORT: HoldingSort = { column: 'weight', direction: 'descending' };

/** Where the member's last sort is kept for the browser session, as on the studies list. */
export const HOLDING_SORT_KEY = 'holdings-sort';

/** A sort read back from the session; anything else gives the default. */
export function readHoldingSort(stored: string | null): HoldingSort {
	try {
		const sort = JSON.parse(stored ?? '') as Partial<HoldingSort>;
		if (
			HOLDING_COLUMNS.includes(sort.column as HoldingColumn) &&
			(sort.direction === 'ascending' || sort.direction === 'descending')
		) {
			return { column: sort.column as HoldingColumn, direction: sort.direction };
		}
	} catch {
		// Not a sort: the default.
	}
	return DEFAULT_HOLDING_SORT;
}

/** A header chosen: the other direction for the column in force, else its natural first one
 * (texts A→Z and dates oldest first; amounts and weights highest first; zones from the buy zone). */
export function nextHoldingSort(current: HoldingSort, column: HoldingColumn): HoldingSort {
	if (current.column === column) {
		return { column, direction: current.direction === 'ascending' ? 'descending' : 'ascending' };
	}
	const highFirst = ['quantity', 'average', 'cost_chf', 'value_chf', 'gain_chf', 'weight'].includes(column);
	return { column, direction: highFirst ? 'descending' : 'ascending' };
}

/** The order of the zones along the forecast range, as on the studies list. */
const ZONE_ORDER: Record<Exclude<Position, null>, number> = {
	forecast_to_review: 0,
	buy: 1,
	hold: 2,
	sell: 3,
	above_forecast_high: 4
};

const decimal = (value: string | null | undefined): number | null =>
	value === null || value === undefined ? null : Number(value);

/** The value a line sorts by in a column: a number, a date or a text; `null` when it has none. The
 * close sorts by the date of its session, since closes in two quote currencies do not compare. */
function valueOf(h: Holding, column: HoldingColumn): number | string | null {
	switch (column) {
		case 'symbol':
			return h.symbol;
		case 'company':
			return h.company ?? h.symbol;
		case 'quantity':
			return decimal(h.quantity);
		case 'average':
			return decimal(h.average);
		case 'cost_chf':
			return decimal(h.cost_chf);
		case 'close':
			return h.close?.session ?? null;
		case 'value_chf':
			return decimal(h.value_chf);
		case 'gain_chf':
			return decimal(h.gain_chf);
		case 'weight':
			return decimal(h.weight);
		case 'zone':
			return h.zone?.position ? ZONE_ORDER[h.zone.position] : null;
	}
}

/** The holdings in the order of `sort`; lines without a value last, in either direction. Texts
 * compare in the member's language. Equal lines keep the order of the symbol. */
export function sortedHoldings(lines: readonly Holding[], sort: HoldingSort, language: string): Holding[] {
	const collator = new Intl.Collator(language, { sensitivity: 'base', numeric: true });
	const sign = sort.direction === 'ascending' ? 1 : -1;
	const compare = (a: number | string, b: number | string): number =>
		typeof a === 'number' && typeof b === 'number'
			? a === b
				? 0
				: a < b
					? -1
					: 1
			: collator.compare(String(a), String(b));
	const tie = (a: Holding, b: Holding) =>
		collator.compare(a.symbol, b.symbol) || collator.compare(a.quote_currency, b.quote_currency);
	return [...lines].sort((a, b) => {
		const va = valueOf(a, sort.column);
		const vb = valueOf(b, sort.column);
		if (va === null && vb === null) return tie(a, b);
		if (va === null) return 1;
		if (vb === null) return -1;
		return sign * compare(va, vb) || tie(a, b);
	});
}
