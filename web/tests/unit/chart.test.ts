import { describe, expect, test } from 'vitest';
import {
	amountDomain,
	amountTicks,
	fittedDomain,
	growthAt,
	sameDecades,
	spaced,
	ticks125,
	yearStride,
	linearDomain,
	linearTicks,
	logDomain,
	logTicks,
	runs,
	scale,
	snap,
	stepped,
	valueAt
} from '../../src/lib/chart.ts';

describe('the semi-log scale', () => {
	test('covers whole decades and ticks 1, 2, 5', () => {
		expect(logDomain([3.05, 146, 50])).toEqual({ lo: 1, hi: 1000, log: true });
		expect(logTicks({ lo: 1, hi: 100, log: true })).toEqual([1, 2, 5, 10, 20, 50, 100]);
		expect(logDomain([])).toBeNull();
		expect(logDomain([0, -3])).toBeNull();
	});

	test('places equal ratios at equal distances', () => {
		const d = { lo: 1, hi: 100, log: true };
		expect(scale(d, 1, 300, 0)).toBe(300);
		expect(scale(d, 10, 300, 0)).toBeCloseTo(150);
		expect(scale.invert(d, 150, 300, 0)).toBeCloseTo(10);
	});
});

describe('a fitted axis (story 3.11)', () => {
	test('E03-REQ-145 — runs from the 1-2-5 tick below the lowest value to the one above the highest', () => {
		// Nestlé-like: EPS 3.1–4.4, prices 62–118; sales 85'000–95'000 millions.
		expect(fittedDomain([3.1, 4.4, 62, 118])).toEqual({ lo: 2, hi: 200, log: true });
		expect(fittedDomain([85_000, 95_000])).toEqual({ lo: 50_000, hi: 100_000, log: true });
		expect(fittedDomain([2, 5])).toEqual({ lo: 2, hi: 5, log: true });
		expect(fittedDomain([0, -1, NaN])).toBeNull();
		const flat = fittedDomain([5, 5])!;
		expect(flat.hi).toBeGreaterThan(flat.lo);
	});

	test('E03-REQ-146 — ticks 1, 2 and 5 of each decade inside the axis', () => {
		expect(ticks125({ lo: 2, hi: 200, log: true })).toEqual([2, 5, 10, 20, 50, 100, 200]);
		expect(ticks125({ lo: 0.03, hi: 0.3, log: true })).toEqual([0.05, 0.1, 0.2]);
	});

	test('E03-REQ-146 — a label too close to one kept is left out, from the bottom up', () => {
		const kept = spaced([300, 295, 280, 250, 249, 200], 12);
		expect(kept).toEqual([true, false, true, true, false, true]);
	});

	test('E03-REQ-148 — two axes give a decade the same height', () => {
		const [sales, share] = sameDecades(
			{ lo: 50_000, hi: 100_000, log: true },
			{ lo: 2, hi: 200, log: true }
		);
		expect(Math.log10(sales.hi / sales.lo)).toBeCloseTo(2);
		expect(Math.sqrt(sales.lo * sales.hi)).toBeCloseTo(Math.sqrt(5e9));
		expect(share).toEqual({ lo: 2, hi: 200, log: true });
	});

	test('E03-REQ-150 — year labels skip years when the years are too close', () => {
		expect(yearStride(40, 20)).toBe(1);
		expect(yearStride(15, 20)).toBe(2);
		expect(yearStride(6, 20)).toBe(4);
	});
});

describe('the linear scale', () => {
	test('starts at zero and ends on a multiple of five', () => {
		expect(linearDomain([12.3, 21.4])).toEqual({ lo: 0, hi: 30, log: false });
		expect(linearTicks({ lo: 0, hi: 30, log: false })).toEqual([0, 5, 10, 15, 20, 25, 30]);
	});
});

describe('an axis of amounts (story 9)', () => {
	test('starts at zero and ends at the 1-2-5 step above every value', () => {
		const d = amountDomain([10075, 10084, 9015, 10000, 9000]);
		expect(d).toEqual({ lo: 0, hi: 12000, log: false, step: 2000 });
		expect(amountTicks(d!)).toEqual([0, 2000, 4000, 6000, 8000, 10000, 12000]);
		expect(amountDomain([16500, 15000])).toEqual({ lo: 0, hi: 20000, log: false, step: 5000 });
	});

	test('goes below zero for a value below it, and has a span without a value', () => {
		const d = amountDomain([-1200, 4000]);
		expect(d).toEqual({ lo: -2000, hi: 4000, log: false, step: 1000 });
		expect(amountTicks(d!)).toEqual([-2000, -1000, 0, 1000, 2000, 3000, 4000]);
		expect(amountDomain([0, 0])).toEqual({ lo: 0, hi: 1, log: false, step: 1 });
		expect(amountDomain([])).toBeNull();
	});
});

describe('a value at the step of a line', () => {
	test('snaps to one decimal, without a negative zero', () => {
		expect(snap(9.349)).toBe('9.3');
		expect(snap(-0.04)).toBe('0.0');
		expect(snap(-2.26)).toBe('-2.3');
	});

	test('moves one step from where it is, onto the grid', () => {
		expect(stepped('9.3', 1)).toBe('9.4');
		expect(stepped('9.3', -1)).toBe('9.2');
		expect(stepped('9.35', 1)).toBe('9.4');
		expect(stepped('9.35', -1)).toBe('9.3');
		expect(stepped('0.0', -1)).toBe('-0.1');
	});

	test('turns an end of a projection into a growth and back', () => {
		expect(growthAt(100, 5, 161.051)).toBeCloseTo(10);
		expect(valueAt(100, 5, 10)).toBeCloseTo(161.051);
	});
});

describe('the runs of a series', () => {
	test('a year without a value breaks the line (E03-REQ-125)', () => {
		const series = [
			{ year: 2019, eps: '1' },
			{ year: 2020, eps: '1.1' },
			{ year: 2021, eps: null },
			{ year: 2022, eps: '1.3' }
		];
		const found = runs(series, (p) => p.eps !== null).map((run) => run.map((p) => p.year));
		expect(found).toEqual([[2019, 2020], [2022]]);
		expect(runs([], () => true)).toEqual([]);
	});
});
