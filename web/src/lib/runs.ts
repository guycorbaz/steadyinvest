// The log of the runs in words (E04-REQ-19, 20): each security once, whatever its phases say.
import type { Run } from './commands.ts';

/** How many securities were not updated: one that failed in two phases counts once. A failure of
 * the statements alone leaves the security updated: it counts apart, as the rates do. */
export const failedCount = (run: Run): number =>
	new Set(run.failed.filter((f) => f.phase !== 'statements').map((f) => f.symbol)).size;

/** How many securities did not get their statements (E04-REQ-61). */
export const statementsFailedCount = (run: Run): number =>
	new Set(run.failed.filter((f) => f.phase === 'statements').map((f) => f.symbol)).size;

export type Failures = { cause: string; splits: boolean; statements: boolean; symbols: string[] };

/** The failed securities of a run, gathered under their cause. `splits`: the split feed failed, so
 * that no price was asked; `statements`: the statements were not fetched, the price may be
 * (E04-REQ-61). */
export function failures(run: Run): Failures[] {
	const gathered: Failures[] = [];
	for (const { symbol, phase, cause } of run.failed) {
		const splits = phase === 'splits';
		const statements = phase === 'statements';
		const known = gathered.find(
			(g) => g.cause === cause && g.splits === splits && g.statements === statements
		);
		if (known) known.symbols.push(symbol);
		else gathered.push({ cause, splits, statements, symbols: [symbol] });
	}
	return gathered;
}

/** A rate as the page shows it: exact as stored up to 6 decimals, rounded half up, its trailing
 * zeros trimmed. Below 1, the 6 decimals count from the first one that is not zero, so that
 * 0.0057341234 reads 0.00573412; at 1 or above, from the decimal point, so that 1.23456789 reads
 * 1.234568. `0.881500` reads `0.8815`. */
export function rateText(value: string): string {
	const [whole = '0', fraction = ''] = value.split('.');
	const leading = /^0*$/.test(whole) ? (fraction.match(/^0*/)?.[0].length ?? 0) : 0;
	const kept = leading + 6;
	if (fraction.length <= kept) return trim(whole, fraction);
	const digits = BigInt(whole + fraction.slice(0, kept)) + ((fraction[kept] ?? '0') >= '5' ? 1n : 0n);
	const text = digits.toString().padStart(kept + 1, '0');
	return trim(text.slice(0, text.length - kept), text.slice(text.length - kept));
}

function trim(whole: string, fraction: string): string {
	const shown = fraction.replace(/0+$/, '');
	return shown === '' ? whole : `${whole}.${shown}`;
}

/** E04-REQ-101 — the length of a run: two requests a security (its split feed, its prices), two
 * more when its statements are read at every run (E04-REQ-62), and one a currency in use (its rate
 * to CHF), each after the pause of a run; the answers themselves are left out. In seconds. */
export function runLength(
	securities: number,
	pause: number,
	currencies = 0,
	statementsDaily = false
): number {
	return (securities * (statementsDaily ? 4 : 2) + currencies) * pause;
}
