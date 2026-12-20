// The log of the runs in words (E04-REQ-19, 20): each security once, whatever its phases say.
import type { Run } from './commands.ts';

/** How many securities were not updated: one that failed in two phases counts once. */
export const failedCount = (run: Run): number => new Set(run.failed.map((f) => f.symbol)).size;

export type Failures = { cause: string; splits: boolean; symbols: string[] };

/** The failed securities of a run, gathered under their cause. `splits`: only the split feed
 * failed so; the same cause in both phases is said once, as that of the security. */
export function failures(run: Run): Failures[] {
	const elsewhere = (symbol: string, cause: string) =>
		run.failed.some((f) => f.symbol === symbol && f.cause === cause && f.phase !== 'splits');
	const gathered: Failures[] = [];
	for (const { symbol, phase, cause } of run.failed) {
		const splits = phase === 'splits';
		if (splits && elsewhere(symbol, cause)) continue;
		const known = gathered.find((g) => g.cause === cause && g.splits === splits);
		if (!known) gathered.push({ cause, splits, symbols: [symbol] });
		else if (!known.symbols.includes(symbol)) known.symbols.push(symbol);
	}
	return gathered;
}
