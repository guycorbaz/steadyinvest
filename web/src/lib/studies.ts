// Story 3.13 — the order of the studies list (E03-REQ-176 to 179). The figures come from the
// server (AD-10); this file only orders the lines by them. No figure is calculated here.
import type { Position, Ratio, StudyLine } from './commands.ts';

/** The sortable columns of the list, in the order of the table (review of #342): what says which
 * security deserves a look first, the administration of the study last. */
export const COLUMNS = [
	'company',
	'zone',
	'range',
	'ratio',
	'return',
	'eps_growth',
	'price_date',
	'ticker',
	'state',
	'validated',
	'editor',
	'notes'
] as const;
export type Column = (typeof COLUMNS)[number];
export type Direction = 'ascending' | 'descending';
export type Sort = { column: Column; direction: Direction };

/** Without a sort chosen in the session: the projected total return, highest first (E03-REQ-177). */
export const DEFAULT_SORT: Sort = { column: 'return', direction: 'descending' };

/** Where the member's last sort is kept for the browser session (E03-REQ-179). */
export const SORT_KEY = 'studies-sort';

/** Where « Show archived » is kept for the browser session (E03-REQ-193). */
export const ARCHIVED_KEY = 'studies-archived';

/** A sort read back from the session; anything else gives the default. */
export function readSort(stored: string | null): Sort {
	try {
		const sort = JSON.parse(stored ?? '') as Partial<Sort>;
		if (
			COLUMNS.includes(sort.column as Column) &&
			(sort.direction === 'ascending' || sort.direction === 'descending')
		) {
			return { column: sort.column as Column, direction: sort.direction };
		}
	} catch {
		// Not a sort: the default.
	}
	return DEFAULT_SORT;
}

/** A header chosen: the other direction for the column in force, else its natural first one
 * (texts and dates A→Z and oldest first; figures highest first, except the position in the range,
 * whose lowest values stand nearest the buy zone). */
export function nextSort(current: Sort, column: Column): Sort {
	if (current.column === column) {
		return {
			column,
			direction: current.direction === 'ascending' ? 'descending' : 'ascending'
		};
	}
	const highFirst = ['ratio', 'eps_growth', 'return', 'notes'].includes(column);
	return { column, direction: highFirst ? 'descending' : 'ascending' };
}

/** The order of the zones along the forecast range. */
const ZONE_ORDER: Record<Exclude<Position, null>, number> = {
	forecast_to_review: 0,
	buy: 1,
	hold: 2,
	sell: 3,
	above_forecast_high: 4
};

const decimal = (value: string | null): number | null => (value === null ? null : Number(value));

/** A ratio without downside (∞) above every number; an unknown one has no value. */
function ratioValue(ratio: Ratio | null): number | null {
	if (!ratio || ratio.kind === 'unknown') return null;
	return ratio.kind === 'unbounded' ? Number.POSITIVE_INFINITY : Number(ratio.value);
}

/** The value a line sorts by in a column: a number, or a text compared in the member's language;
 * `null` when the line has none. */
function valueOf(
	line: StudyLine,
	column: Column,
	text: (line: StudyLine, column: Column) => string
): number | string | null {
	switch (column) {
		case 'zone':
			return line.zone ? ZONE_ORDER[line.zone] : null;
		case 'range':
			return decimal(line.range);
		case 'ratio':
			return ratioValue(line.ratio);
		case 'eps_growth':
			return decimal(line.eps_growth);
		case 'return':
			return decimal(line.return);
		case 'notes':
			return line.notes;
		case 'price_date':
			return line.price_date;
		case 'validated':
			return line.validated_at;
		case 'editor':
			return line.editor;
		default:
			return text(line, column);
	}
}

/**
 * The lines in the order of `sort`; lines without a value last, in either direction (E03-REQ-177).
 * Texts compare in the member's language (E03-REQ-178). Equal lines keep the order of the company
 * name, then the ticker.
 */
export function sorted(
	lines: readonly StudyLine[],
	sort: Sort,
	language: string,
	text: (line: StudyLine, column: Column) => string
): StudyLine[] {
	const collator = new Intl.Collator(language, {
		sensitivity: 'base',
		numeric: true
	});
	const sign = sort.direction === 'ascending' ? 1 : -1;
	const compare = (a: number | string, b: number | string): number =>
		typeof a === 'number' && typeof b === 'number'
			? a === b
				? 0
				: a < b
					? -1
					: 1
			: collator.compare(String(a), String(b));
	const tie = (a: StudyLine, b: StudyLine) =>
		collator.compare(text(a, 'company'), text(b, 'company')) ||
		collator.compare(a.symbol, b.symbol);
	return [...lines].sort((a, b) => {
		const va = valueOf(a, sort.column, text);
		const vb = valueOf(b, sort.column, text);
		if (va === null && vb === null) return tie(a, b);
		if (va === null) return 1;
		if (vb === null) return -1;
		return sign * compare(va, vb) || tie(a, b);
	});
}

/** Where the price stands against the range: from the zone of the server, never from the rounded
 * percentage, so that the bar and the zone agree at 100.04 % and just under 0 % (E03-REQ-186). */
export function sideOf(position: Position): 'below' | 'above' | 'in' {
	if (position === 'forecast_to_review') return 'below';
	return position === 'above_forecast_high' ? 'above' : 'in';
}

/** The marker of the position in the range, in percent of the bar's width: held inside it, so
 * that a price above the forecast high stands at the right end and one below the low at the left
 * end (E03-REQ-186). The text beside the bar says which. */
export function markerAt(range: string): number {
	return Math.min(100, Math.max(0, Number(range)));
}
