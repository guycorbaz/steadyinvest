// Placing points on the charts of a study (E03-REQ-83 to 88). Floating point is used here only to
// place what the server calculated, and to turn a pointer position into the value a member would
// type, at the step of the line (AD-10): every figure shown comes back from the server.

/** The values an axis covers: whole decades on a semi-log axis. */
export type Domain = { lo: number; hi: number; log: boolean };

/** The step of a judgment line: 0.1 % a year for a growth, 0.1 for a P/E (E03-REQ-88). */
export const STEP = 0.1;

/** The decades that hold every positive value, or `null` when there is none. */
export function logDomain(values: number[]): Domain | null {
	const positive = values.filter((v) => Number.isFinite(v) && v > 0);
	if (positive.length === 0) return null;
	const lo = 10 ** Math.floor(Math.log10(Math.min(...positive)));
	let hi = 10 ** Math.ceil(Math.log10(Math.max(...positive)));
	if (hi <= lo) hi = lo * 10;
	return { lo, hi, log: true };
}

/** 1, 2 and 5 of each decade of a semi-log axis, as printed on the NAIC form. */
export function logTicks(domain: Domain): number[] {
	const ticks: number[] = [];
	for (let decade = domain.lo; decade < domain.hi; decade *= 10) {
		for (const m of [1, 2, 5]) ticks.push(Number((decade * m).toPrecision(12)));
	}
	ticks.push(domain.hi);
	return ticks;
}

/** Story 3.11 (E03-REQ-145) — the 1-2-5 tick at or below a positive value. */
export function tickAtOrBelow(value: number): number {
	const base = 10 ** Math.floor(Math.log10(value));
	for (const m of [5, 2, 1]) if (m * base <= value * (1 + 1e-9)) return Number((m * base).toPrecision(12));
	return base;
}

/** The 1-2-5 tick at or above a positive value. */
export function tickAtOrAbove(value: number): number {
	const base = 10 ** Math.floor(Math.log10(value));
	for (const m of [1, 2, 5, 10]) if (m * base >= value * (1 - 1e-9)) return Number((m * base).toPrecision(12));
	return 10 * base;
}

/** E03-REQ-145 — an axis fitted to the values it draws: from the 1-2-5 tick at or below the lowest
 * to the one at or above the highest; `null` without a positive value. */
export function fittedDomain(values: number[]): Domain | null {
	const positive = values.filter((v) => Number.isFinite(v) && v > 0);
	if (positive.length === 0) return null;
	const lo = tickAtOrBelow(Math.min(...positive));
	let hi = tickAtOrAbove(Math.max(...positive));
	if (hi <= lo) hi = tickAtOrAbove(lo * 1.01);
	return { lo, hi, log: true };
}

/** The 1, 2 and 5 of each decade inside an axis, as on the NAIC form (E03-REQ-146). */
export function ticks125(domain: Domain): number[] {
	const ticks: number[] = [];
	const first = Math.floor(Math.log10(domain.lo));
	const last = Math.ceil(Math.log10(domain.hi));
	for (let k = first; k <= last; k++) {
		for (const m of [1, 2, 5]) {
			const v = Number((m * 10 ** k).toPrecision(12));
			if (v >= domain.lo * (1 - 1e-9) && v <= domain.hi * (1 + 1e-9)) ticks.push(v);
		}
	}
	return ticks;
}

/** E03-REQ-148 — two axes that give a decade the same height: the shorter is widened about its
 * middle to the span of the longer, so that equal slopes are equal growth on either. */
export function sameDecades(a: Domain, b: Domain): [Domain, Domain] {
	const span = Math.max(Math.log10(a.hi / a.lo), Math.log10(b.hi / b.lo));
	const widen = (d: Domain): Domain => {
		if (Math.log10(d.hi / d.lo) >= span - 1e-12) return d;
		const mid = (Math.log10(d.lo) + Math.log10(d.hi)) / 2;
		return { lo: 10 ** (mid - span / 2), hi: 10 ** (mid + span / 2), log: true };
	};
	return [widen(a), widen(b)];
}

/** E03-REQ-146 — which labels of an axis are kept, from the bottom up: each at least `gap` above
 * the last one kept. `positions` are heights from the top (larger is lower). */
export function spaced(positions: number[], gap: number): boolean[] {
	const kept = positions.map(() => false);
	const order = positions.map((_, i) => i).sort((a, b) => positions[b]! - positions[a]!);
	let last: number | null = null;
	for (const i of order) {
		if (last === null || last - positions[i]! >= gap) {
			kept[i] = true;
			last = positions[i]!;
		}
	}
	return kept;
}

/** E03-REQ-150 — every how many years a year label stands: 1 while a label of `width` fits in a
 * year's `step`, else the smallest stride that fits. */
export function yearStride(step: number, width: number): number {
	return step <= 0 ? 1 : Math.max(1, Math.ceil(width / step));
}

/** From zero to the next multiple of five above every value, with room above the highest. */
export function linearDomain(values: number[]): Domain | null {
	const finite = values.filter((v) => Number.isFinite(v) && v > 0);
	if (finite.length === 0) return null;
	const hi = Math.max(5, Math.ceil((Math.max(...finite) * 1.25) / 5) * 5);
	return { lo: 0, hi, log: false };
}

export function linearTicks(domain: Domain): number[] {
	const every = domain.hi > 60 ? 20 : domain.hi > 30 ? 10 : 5;
	const ticks: number[] = [];
	for (let v = domain.lo; v <= domain.hi; v += every) ticks.push(v);
	return ticks;
}

/** The 1-2-5 step of an axis that cuts `span` into about `parts` parts. */
function niceStep(span: number, parts: number): number {
	const rough = span / parts;
	const base = 10 ** Math.floor(Math.log10(rough));
	for (const m of [1, 2, 5]) if (m * base >= rough * (1 - 1e-9)) return m * base;
	return 10 * base;
}

/** A linear axis with the step of its ticks. */
export type AmountDomain = Domain & { step: number };

/** Story 9 (E05-REQ-99) — a linear axis of amounts: from zero, or from the lowest value below it,
 * to the next step above every value, in 1-2-5 steps; `null` without a value. */
export function amountDomain(values: number[]): AmountDomain | null {
	const finite = values.filter((v) => Number.isFinite(v));
	if (finite.length === 0) return null;
	const low = Math.min(0, ...finite);
	const high = Math.max(0, ...finite);
	if (high === low) return { lo: 0, hi: 1, log: false, step: 1 };
	const step = niceStep(high - low, 6);
	return { lo: Math.floor(low / step) * step, hi: Math.ceil(high / step) * step, log: false, step };
}

/** The ticks of an amount axis, at its step. */
export function amountTicks(domain: AmountDomain): number[] {
	const step = domain.step;
	const ticks: number[] = [];
	for (let k = Math.round(domain.lo / step); k * step <= domain.hi * (1 + 1e-9) + 1e-9; k++) {
		ticks.push(Number((k * step).toPrecision(12)));
	}
	return ticks;
}

/** The position of `value` between `from` (at `lo`) and `to` (at `hi`). */
export function scale(domain: Domain, value: number, from: number, to: number): number {
	const t = domain.log
		? (Math.log(value) - Math.log(domain.lo)) / (Math.log(domain.hi) - Math.log(domain.lo))
		: (value - domain.lo) / (domain.hi - domain.lo);
	return from + t * (to - from);
}

/** The value at a position: the inverse of `scale`. */
scale.invert = (domain: Domain, position: number, from: number, to: number): number => {
	const t = (position - from) / (to - from);
	return domain.log
		? Math.exp(Math.log(domain.lo) + t * (Math.log(domain.hi) - Math.log(domain.lo)))
		: domain.lo + t * (domain.hi - domain.lo);
};

/** A number at the step of a line, as a member would type it: one decimal. */
export function snap(value: number): string {
	const tenths = Math.round(value / STEP);
	return (tenths === 0 ? 0 : tenths / 10).toFixed(1);
}

/** One step up (`1`) or down (`-1`) from a value, onto the grid of the step first. */
export function stepped(value: string, direction: 1 | -1): string {
	const tenths = Number(value) * 10;
	const next = direction > 0 ? Math.floor(tenths + 1e-6) + 1 : Math.ceil(tenths - 1e-6) - 1;
	return snap(next / 10);
}

/** The growth a year that leads from `from` to `to` in `years`, percent: for placing only. */
export function growthAt(from: number, years: number, to: number): number {
	return ((to / from) ** (1 / years) - 1) * 100;
}

/** Where a growth leads from `from` in `years`: for placing only. */
export function valueAt(from: number, years: number, growth: number): number {
	return from * (1 + growth / 100) ** years;
}

/** E03-REQ-125 — the runs of a series between its gaps: a year without a positive value breaks
 * the line, so that a gap year shows as a gap. Each run lists its years in order. */
export function runs<T>(series: T[], present: (point: T) => boolean): T[][] {
	const out: T[][] = [];
	let run: T[] = [];
	for (const point of series) {
		if (present(point)) run.push(point);
		else if (run.length > 0) {
			out.push(run);
			run = [];
		}
	}
	if (run.length > 0) out.push(run);
	return out;
}
