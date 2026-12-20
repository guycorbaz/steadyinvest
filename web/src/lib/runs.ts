// The log of the runs in words (E04-REQ-19, 20): each security once, whatever its phases say.
import type { Run } from './commands.ts';

/** How many securities were not updated: one that failed in two phases counts once. */
export const failedCount = (run: Run): number => new Set(run.failed.map((f) => f.symbol)).size;

export type Failures = { cause: string; splits: boolean; symbols: string[] };

/** The failed securities of a run, gathered under their cause. `splits`: the split feed failed, so
 * that no price was asked. */
export function failures(run: Run): Failures[] {
	const gathered: Failures[] = [];
	for (const { symbol, phase, cause } of run.failed) {
		const splits = phase === 'splits';
		const known = gathered.find((g) => g.cause === cause && g.splits === splits);
		if (known) known.symbols.push(symbol);
		else gathered.push({ cause, splits, symbols: [symbol] });
	}
	return gathered;
}
