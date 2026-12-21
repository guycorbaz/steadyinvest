// A security that fails in two phases of a run is one security not updated; a failed split feed and
// failed statements are told apart from a failed price.
import { expect, test } from 'vitest';
import type { Run } from '../../src/lib/commands';
import { failedCount, failures, rateText, runLength, statementsFailedCount } from '../../src/lib/runs';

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

test('a security counts once, and a failed split feed or statements are told apart', () => {
	const failed = run([
		['A.SW', 'splits', 'network'],
		['B.SW', 'prices', 'network'],
		['C.SW', 'prices', 'network'],
		['C.SW', 'statements', 'unknown_ticker']
	]);
	// C.SW failed its prices too; a failure of the statements alone counts apart.
	expect(failedCount(failed)).toBe(3);
	expect(statementsFailedCount(failed)).toBe(1);
	expect(failedCount(run([['D.SW', 'statements', 'network']]))).toBe(0);
	expect(failures(failed)).toEqual([
		{ cause: 'network', splits: true, statements: false, symbols: ['A.SW'] },
		{ cause: 'network', splits: false, statements: false, symbols: ['B.SW', 'C.SW'] },
		{ cause: 'unknown_ticker', splits: false, statements: true, symbols: ['C.SW'] }
	]);
	expect(failedCount(run([]))).toBe(0);
});

test('a run lasts two requests a security, each after the pause of a run', () => {
	expect(runLength(0, 5)).toBe(0);
	expect(runLength(50, 5)).toBe(500);
	expect(runLength(3, 1)).toBe(6);
});

test('statements at every run add two requests a security', () => {
	expect(runLength(3, 1, 0, true)).toBe(12);
	expect(runLength(3, 1, 2, true)).toBe(14);
	expect(runLength(3, 1, 2, false)).toBe(8);
});

test('each currency in use adds one request for its rate', () => {
	expect(runLength(2, 5, 2)).toBe(30);
	expect(runLength(0, 5, 1)).toBe(5);
});

test('a rate shows up to 6 significant decimals, rounded half up, without trailing zeros', () => {
	expect(rateText('0.881500')).toBe('0.8815');
	expect(rateText('0.9421')).toBe('0.9421');
	expect(rateText('1.12345649')).toBe('1.123456');
	expect(rateText('1.1234565')).toBe('1.123457');
	expect(rateText('0.0057341234')).toBe('0.00573412');
	expect(rateText('0.99999999')).toBe('1');
	expect(rateText('1.0000004')).toBe('1');
	expect(rateText('110.5')).toBe('110.5');
	expect(rateText('2')).toBe('2');
});
