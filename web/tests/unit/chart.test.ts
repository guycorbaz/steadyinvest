import { describe, expect, test } from 'vitest';
import {
	growthAt,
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

describe('the linear scale', () => {
	test('starts at zero and ends on a multiple of five', () => {
		expect(linearDomain([12.3, 21.4])).toEqual({ lo: 0, hi: 30, log: false });
		expect(linearTicks({ lo: 0, hi: 30, log: false })).toEqual([0, 5, 10, 15, 20, 25, 30]);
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
