// A security that fails in two phases of a run is one security not updated, and each cause names
// it once.
import { expect, test } from 'vitest';
import type { Run } from '../../src/lib/commands';
import { failedCount, failures } from '../../src/lib/runs';

const run = (failed: [string, string, string][]): Run => ({
	id: 'r',
	kind: 'manual',
	started_at: '2026-12-20T08:00:00Z',
	ended_at: '2026-12-20T08:01:00Z',
	stop: null,
	updated: 0,
	failed: failed.map(([symbol, phase, cause]) => ({ symbol, phase, cause })),
	calls: 0
});

test('a security that fails in two phases counts once', () => {
	const both = run([
		['A.SW', 'splits', 'unknown_ticker'],
		['A.SW', 'prices', 'unknown_ticker'],
		['B.SW', 'splits', 'network'],
		['B.SW', 'prices', 'no_close'],
		['C.SW', 'prices', 'unknown_ticker']
	]);
	expect(failedCount(both)).toBe(3);
	expect(failures(both)).toEqual([
		{ cause: 'unknown_ticker', splits: false, symbols: ['A.SW', 'C.SW'] },
		{ cause: 'network', splits: true, symbols: ['B.SW'] },
		{ cause: 'no_close', splits: false, symbols: ['B.SW'] }
	]);
	expect(failedCount(run([]))).toBe(0);
});
