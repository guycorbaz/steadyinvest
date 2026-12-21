// A page follows a run until it ends, also over a restart of the server: the "Data provider" page
// and the watchlist share this loop (E04-REQ-117), and say how a run ended in the same words.
import type { Refusal, Run } from './commands.ts';
import { failedCount, statementsFailedCount } from './runs.ts';
import { session } from './session.svelte.ts';
import { t } from './text.svelte.ts';

const FOLLOW_MS = 1000;
/** Failed reads in a row before the page says why and asks less often. */
const TRIES = 3;
const SLOW_MS = 5000;

export type Following = {
	/** Whether the page is still open. */
	open: () => boolean;
	/** Whether a run still goes, as the last read said. */
	underWay: () => boolean;
	/** Read the runs again. */
	take: () => Promise<void>;
	/** The reads failed `TRIES` times in a row: why. */
	refused: (refusal: Refusal) => void;
};

/** Ask every second until no run goes, every 5 seconds after three failed reads. */
export async function followRuns(f: Following): Promise<void> {
	let failures = 0;
	while (f.open() && f.underWay()) {
		await new Promise((done) => setTimeout(done, failures < TRIES ? FOLLOW_MS : SLOW_MS));
		if (!f.open()) return;
		const failed = await session.attempt(f.take);
		failures = failed ? failures + 1 : 0;
		if (failed && failures >= TRIES) f.refused(failed);
	}
}

export const causeOfStop = (code: string) => t(`cause-${code.replaceAll('_', '-')}`);

/** How a run ended, as the "Data provider" page says it: securities, rates and statements apart
 * (E04-REQ-55, 61). */
export function runOutcome(run: Run): string {
	const rates = run.rates_failed.length;
	const statements = statementsFailedCount(run);
	const ended = run.stop
		? t('runs-stopped', { cause: causeOfStop(run.stop) })
		: t('runs-done', { updated: run.updated, failed: failedCount(run) });
	return [
		ended,
		rates === 0 ? '' : t('runs-done-rates', { count: rates }),
		statements === 0 ? '' : t('runs-done-statements', { count: statements })
	]
		.filter((part) => part !== '')
		.join(' ');
}

/** How a run ended, in the words of the watchlist: « 3 titres mis à jour », or the cause of its
 * stop (E04-REQ-117). The securities left out are those of its lines. */
export function watchlistOutcome(run: Run): string {
	if (run.stop) return t('watchlist-run-stopped', { cause: causeOfStop(run.stop) });
	const failed = failedCount(run);
	const done = t('watchlist-run-done', { updated: run.updated });
	return failed === 0 ? done : `${done} ${t('watchlist-run-failed', { failed })}`;
}
