// Epic 5, story 4 — the order of the holdings of the Portfolio page (E05-REQ-55): by weight,
// highest first, and each column sortable as on the studies list. The values come from the server
// (E05-REQ-54); this file orders the lines by them and words the prices they rest on. No value is
// calculated here.
import type { Holding, Position } from './commands.ts';
import { shortDay, t } from './text.svelte';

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
	'dividends_chf',
	'weight',
	'zone',
	'stop'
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
	const highFirst = ['quantity', 'average', 'cost_chf', 'value_chf', 'gain_chf', 'dividends_chf', 'weight'].includes(column);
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
		case 'dividends_chf':
			return decimal(h.dividends_chf);
		case 'weight':
			return decimal(h.weight);
		case 'zone':
			return h.zone?.position ? ZONE_ORDER[h.zone.position] : null;
		// A stop sorts by the distance from the latest close down to its level: nearest first.
		case 'stop':
			return decimal(h.stop?.distance);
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

/** The price the zone is read at, when it is not the close of the value: typed in the study by a
 * member, or of another session; `null` when it is that close. */
export function zonePriceText(h: Holding): string | null {
	const p = h.zone_price;
	if (!p) return null;
	const date = shortDay(p.session);
	if (p.typed_by == null) return t('portfolio-zone-at-close', { date });
	return p.typed_by === ''
		? t('portfolio-zone-at-typed-unknown', { date })
		: t('portfolio-zone-at-typed', { name: p.typed_by, date });
}

/** Who typed the price that stands in for a close; the server sends an empty name when the author
 * is no longer known, which reads in neutral words. */
export const closeTypedText = (name: string) =>
	name === '' ? t('portfolio-close-typed-unknown') : t('portfolio-close-typed-by', { name });
