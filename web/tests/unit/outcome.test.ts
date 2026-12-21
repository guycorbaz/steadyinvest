// What a page says of a run it started and of a refused one (owner's trial of 0.1.0-rc.2): the
// watchlist counts the securities updated or names the stop (E04-REQ-117), and the budget refusal
// writes its counts in the member's number format (E04-REQ-115).
import { afterEach, expect, test } from 'vitest';
import { Refusal, type Run } from '../../src/lib/commands';
import { watchlistOutcome } from '../../src/lib/follow';
import { useLanguage, useNumberFormat } from '../../src/lib/text.svelte';

const run = (updated: number, stop: string | null, failed: string[] = []): Run => ({
	id: 'r',
	kind: 'selection',
	started_at: '2026-12-20T08:00:00Z',
	ended_at: '2026-12-20T08:01:00Z',
	stop,
	updated,
	failed: failed.map((symbol) => ({ symbol, phase: 'prices', cause: 'network' })),
	rates_failed: [],
	calls: 0,
	sessions: null
});

afterEach(() => {
	useLanguage('en');
	useNumberFormat('apostrophe');
});

test('the watchlist says how many securities a run updated, or why it stopped', () => {
	useLanguage('fr');
	expect(watchlistOutcome(run(3, null))).toBe('3 titres mis à jour.');
	expect(watchlistOutcome(run(1, null))).toBe('1 titre mis à jour.');
	expect(watchlistOutcome(run(2, null, ['C.SW']))).toBe(
		'2 titres mis à jour. 1 non mis à jour : sa ligne dit pourquoi.'
	);
	expect(watchlistOutcome(run(0, 'budget_reached'))).toBe('Arrêtée : budget du jour atteint.');
	useLanguage('en');
	expect(watchlistOutcome(run(3, null))).toBe('3 securities updated.');
	expect(watchlistOutcome(run(0, 'budget_reached'))).toBe('Stopped: daily budget reached.');
});

test('the budget refusal writes its counts in the member number format', () => {
	useLanguage('fr');
	useNumberFormat('apostrophe');
	const refused = new Refusal('daily_budget_reached', { used: 90000, budget: 90000 });
	expect(refused.text()).toMatch(/^Budget du jour atteint : 90'000 appels sur 90'000\./);
	useLanguage('en');
	useNumberFormat('comma');
	expect(refused.text()).toMatch(/^Daily budget reached: 90,000 calls of 90,000\./);
});
