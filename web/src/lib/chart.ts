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
export function runs<T extends { year: number }>(series: T[], present: (point: T) => boolean): T[][] {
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
