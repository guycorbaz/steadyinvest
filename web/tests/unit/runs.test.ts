// A security that fails in two phases of a run is one security not updated; a failed split feed is
// told apart from a failed price.
import { expect, test } from 'vitest';
import type { Run } from '../../src/lib/commands';
import { failedCount, failures, runLength } from '../../src/lib/runs';

const run = (failed: [string, string, string][]): Run => ({
	id: 'r',
	kind: 'manual',
	started_at: '2026-12-20T08:00:00Z',
	ended_at: '2026-12-20T08:01:00Z',
	stop: null,
	updated: 0,
	failed: failed.map(([symbol, phase, cause]) => ({ symbol, phase, cause })),
	rates_failed: [],
	calls: 0,
	sessions: null
});

test('a security counts once, and a failed split feed is told apart', () => {
	const failed = run([
		['A.SW', 'splits', 'network'],
		['B.SW', 'prices', 'network'],
		['C.SW', 'prices', 'network'],
		['C.SW', 'statements', 'unknown_ticker']
	]);
	expect(failedCount(failed)).toBe(3);
	expect(failures(failed)).toEqual([
		{ cause: 'network', splits: true, symbols: ['A.SW'] },
		{ cause: 'network', splits: false, symbols: ['B.SW', 'C.SW'] },
		{ cause: 'unknown_ticker', splits: false, symbols: ['C.SW'] }
	]);
	expect(failedCount(run([]))).toBe(0);
});

test('a run lasts two requests a security, each after the pause of a run', () => {
	expect(runLength(0, 5)).toBe(0);
	expect(runLength(50, 5)).toBe(500);
	expect(runLength(3, 1)).toBe(6);
});

test('each currency in use adds one request for its rate', () => {
	expect(runLength(2, 5, 2)).toBe(30);
	expect(runLength(0, 5, 1)).toBe(5);
});
