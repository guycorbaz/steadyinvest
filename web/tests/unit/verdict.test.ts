// The words of the verdict bar and of the proposal (E03-REQ-69 to 82): zone names, never advice;
// ∞ and —; "Provisional" in text with the date of its data; the side of the gap from its sign.
import { expect, test } from 'vitest';
import type { Study, Verdict } from '../../src/lib/commands';
import { useLanguage, useNumberFormat } from '../../src/lib/text.svelte';
import {
	gapText,
	integrityText,
	isFull,
	positionText,
	priceText,
	proposalText,
	ratioText,
	updateFailedText,
	verdictSummary,
	warningTexts,
	zoneNowText
} from '../../src/lib/verdict';

const price: Study['price'] = {
	value: '101.50',
	currency: 'CHF',
	date: '2026-12-15',
	source: 'provider',
	author: null,
	at: '2026-12-15T18:00:00Z',
	stale: false
};

test('the zones are named as zones, and a price outside the range is said as such', () => {
	useLanguage('en');
	expect(positionText('buy')).toBe('Buy zone');
	expect(positionText('hold')).toBe('Hold zone');
	expect(positionText('sell')).toBe('Sell zone');
	expect(positionText('forecast_to_review')).toBe('Forecast to review');
	expect(positionText('above_forecast_high')).toBe('Above the forecast high');
	useLanguage('fr');
	expect(positionText('buy')).toBe("Zone d'achat");
	expect(positionText('hold')).toBe('Zone de conservation');
	expect(positionText('sell')).toBe('Zone de vente');
	expect(positionText('forecast_to_review')).toBe('Prévision à revoir');
});

test('a ratio without downside is ∞ and an unknown one is —', () => {
	useLanguage('en');
	useNumberFormat('apostrophe');
	expect(ratioText({ kind: 'ratio', value: '3.2' })).toBe('3.2');
	expect(ratioText({ kind: 'unbounded' })).toBe('∞');
	expect(ratioText({ kind: 'unknown' })).toBe('—');
});

test('a provisional verdict says so in text, with the date of its data and why', () => {
	useLanguage('en');
	const verdict: Verdict = {
		position: 'hold',
		ratio: { kind: 'ratio', value: '2.0' },
		return: '9.5',
		integrity: 'provisional',
		reasons: ['to_review', 'proposed', 'stale'],
		criteria: null
	};
	expect(integrityText(verdict, price, 'validated')).toBe(
		'Provisional · data of 15.12.2026 · figures not checked · a proposed value · price older than 7 days'
	);
	const checked: Verdict = { ...verdict, integrity: 'full', reasons: [] };
	// Screens §4: the full colour and "Every input checked" only for a validated study.
	expect(integrityText(checked, price, 'validated')).toBe('Every input checked');
	expect(isFull(checked, 'validated')).toBe(true);
	expect(integrityText(checked, price, 'draft')).toBe('Provisional · data of 15.12.2026 · not validated');
	expect(isFull(checked, 'draft')).toBe(false);
	// A changed study says so in its state line, not twice (UX review 2026-12-18).
	expect(integrityText(checked, price, 'changed')).toBe('Provisional · data of 15.12.2026');
	expect(isFull(checked, 'changed')).toBe(false);
	const study = { price, verdict, state: 'validated' } as Study;
	expect(verdictSummary(study)).toBe(
		'Hold zone · Price 101.50 CHF of 15.12.2026 · Upside/downside 2.0 · Projected return 9.5 % a year · ' +
			'Provisional · data of 15.12.2026 · figures not checked · a proposed value · price older than 7 days'
	);
});

test('the proposal, its warnings and the gap to the line', () => {
	useLanguage('en');
	useNumberFormat('space');
	const proposal = { growth: '25.0', spread: '31.4', warnings: ['fast_growth', 'irregular'] as const };
	expect(proposalText({ ...proposal, warnings: [...proposal.warnings] })).toBe(
		'Proposed: 25,0 % a year'
	);
	expect(warningTexts({ ...proposal, warnings: [...proposal.warnings] })).toEqual([
		'Above 20 % a year',
		'Earnings too irregular for a line (spread 31,4 %)'
	]);
	expect(gapText('-12.3')).toBe('Latest earnings per share 12,3 % below the line');
	expect(gapText('4.0')).toBe('Latest earnings per share 4,0 % above the line');
	expect(gapText('0.0')).toBe('Latest earnings per share on the line');
	expect(gapText('-0.0')).toBe('Latest earnings per share on the line');
	useNumberFormat('apostrophe');
});

test('a stale price and a failed last update are said in text, in both languages', () => {
	useLanguage('en');
	expect(priceText({ ...price, stale: true })).toBe('Price 101.50 CHF of 15.12.2026, stale');
	expect(priceText(price)).toBe('Price 101.50 CHF of 15.12.2026');
	expect(updateFailedText({ cause: 'network', splits: false })).toBe(
		'Last update failed: EODHD does not answer'
	);
	expect(updateFailedText({ cause: 'unknown_ticker', splits: true })).toBe(
		'Last update failed: split feed, unknown ticker'
	);
	useLanguage('fr');
	expect(priceText({ ...price, stale: true })).toBe('Cours 101.50 CHF du 15.12.2026, périmé');
	expect(updateFailedText({ cause: 'network', splits: false })).toBe(
		'Dernière mise à jour échouée : EODHD ne répond pas'
	);
});

test('E03-REQ-180 — the zone at the latest price is provisional, and a waiting split is the reason', () => {
	useLanguage('fr');
	expect(zoneNowText('buy', false, false)).toBe("Zone d'achat");
	expect(zoneNowText('buy', true, false)).toBe("Zone d'achat, provisoire");
	expect(zoneNowText('buy', true, true)).toBe(
		"Zone d'achat, provisoire : split en attente de confirmation"
	);
	useLanguage('en');
	expect(zoneNowText('hold', true, true)).toBe(
		'Hold zone, provisional: split waiting for confirmation'
	);
});
