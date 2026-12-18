// Numbers as a member types them (E03-REQ-38): a point or a comma for the decimals, with or
// without group separators. Only characters move: no floating point touches the value (AD-10).

/** The typed text as the server reads it (`1234.5`); `''` when empty; `null` when it is not a
 * number. One separator alone is the decimal one, except a comma before three digits when the
 * member's format groups with commas (`1,234` is then 1234); with both, the last one is. */
export function typedNumber(text: string, commaGroups = false): string | null {
	let t = text.replace(/[\s\u00a0\u202f'’]/g, '');
	if (t === '') return '';
	let sign = '';
	if (t.startsWith('-') || t.startsWith('−')) {
		sign = '-';
		t = t.slice(1);
	}
	if (!/^[0-9.,]+$/.test(t)) return null;
	const points = t.split('.').length - 1;
	const commas = t.split(',').length - 1;
	let decimal: string | null = null;
	if (points > 0 && commas > 0) decimal = t.lastIndexOf('.') > t.lastIndexOf(',') ? '.' : ',';
	else if (points === 1) decimal = '.';
	else if (commas === 1 && !(commaGroups && /^\d{1,3},\d{3}$/.test(t))) decimal = ',';
	let whole = t;
	let fraction = '';
	if (decimal) {
		const at = t.lastIndexOf(decimal);
		whole = t.slice(0, at);
		fraction = t.slice(at + 1);
	}
	// Group separators, when there are any, part the digits by three.
	if (/[.,]/.test(whole) && !/^\d{1,3}([.,]\d{3})+$/.test(whole)) return null;
	whole = whole.replace(/[.,]/g, '');
	if (/[.,]/.test(fraction)) return null;
	if (whole === '' && fraction === '') return null;
	if (whole === '') whole = '0';
	return sign + whole + (fraction === '' ? '' : `.${fraction}`);
}

/** An exact value from the server (`1234.5`) as a field shows it for typing: the decimal
 * separator of the member's number format, no group separator. */
export function editable(exact: string | null, decimal: '.' | ','): string {
	return exact == null ? '' : exact.replace('.', decimal);
}
