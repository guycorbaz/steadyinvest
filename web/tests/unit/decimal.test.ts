// E03-REQ-38 — a point or a comma as the decimal separator.
import { expect, test } from 'vitest';
import { editable, typedNumber } from '../../src/lib/decimal';

test('a point or a comma gives the same number', () => {
	expect(typedNumber('12.5')).toBe('12.5');
	expect(typedNumber('12,5')).toBe('12.5');
	expect(typedNumber(' -3 ')).toBe('-3');
	expect(typedNumber('−3,25')).toBe('-3.25');
	expect(typedNumber(',5')).toBe('0.5');
});

test('group separators of every number format are left out', () => {
	expect(typedNumber("1'234.56")).toBe('1234.56');
	expect(typedNumber('1,234.56')).toBe('1234.56');
	expect(typedNumber('1\u00a0234,56')).toBe('1234.56');
	expect(typedNumber('1.234,56')).toBe('1234.56');
	expect(typedNumber('1,234,567')).toBe('1234567');
});

test('in the format 1,234.56, a comma before three digits groups them', () => {
	expect(typedNumber('1,234', true)).toBe('1234');
	expect(typedNumber('12,5', true)).toBe('12.5');
	expect(typedNumber('1,234', false)).toBe('1.234');
});

test('what is not a number is refused, and empty stays empty', () => {
	expect(typedNumber('')).toBe('');
	expect(typedNumber('   ')).toBe('');
	for (const bad of ['abc', '1e3', '12.5.6,1', '1.2.3', '.', '+1', '1-2', '0x10']) {
		expect(typedNumber(bad), bad).toBeNull();
	}
});

test('a field shows the exact value with the decimal separator of the member', () => {
	expect(editable('1234.5', ',')).toBe('1234,5');
	expect(editable('1234.5', '.')).toBe('1234.5');
	expect(editable(null, '.')).toBe('');
});
