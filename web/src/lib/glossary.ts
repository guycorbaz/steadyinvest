// Story 3.12 — the terms of the study, their abbreviations and the help that explains each field.
// The words are in the catalogue: `glossary-<term>` names a term and `glossary-<term>-text` defines
// it; `abbr-<code>` is an abbreviation as the page shows it and `abbr-<code>-full` its full form.

/** The terms of the glossary, in the order of the page; each id is its anchor (`/glossary#pe`). */
export const TERMS = [
	'naic',
	'sales',
	'eps',
	'ttm',
	'high-low-price',
	'dividend',
	'pre-tax-margin',
	'return-on-equity',
	'book-value',
	'ten-years',
	'semi-log',
	'trend-line',
	'excluded-year',
	'growth-rate',
	'horizon',
	'projection-start',
	'estimated-eps',
	'pe',
	'high-low-pe',
	'average-pe',
	'current-pe',
	'relative-value',
	'payout',
	'dividend-yield',
	'forecast-prices',
	'forecast-low-options',
	'zones',
	'range-position',
	'upside-downside',
	'total-return',
	'price-date',
	'split',
	'suspicious-figure',
	'typed-figure',
	'rationale',
	'edit-hand',
	// Shared studies, story 14 — archiving a study.
	'archived-study',
	// Shared studies, story 16 — deleting a study.
	'study-deletion',
	// Epic 5, story 1 — the portfolio.
	'bank-account',
	'cash-in-chf',
	'negative-cash',
	'reversal',
	// Epic 5, story 2 — buys and sells.
	'average-cost',
	'cost-in-chf',
	'settled-amount',
	'typed-rate',
	// Epic 5, story 3 — opening balances.
	'opening-balance',
	// Epic 5, story 4 — market value, gains and weights.
	'market-value',
	'unrealised-gain',
	'weight',
	'incomplete-total',
	// Epic 5, story 9 — the value over time.
	'net-contributions',
	'portfolio-gain',
	'time-weighted-return',
	// Epic 5, story 5 — dividends, fees and other income.
	'withholding-tax',
	'net-dividends',
	// Epic 5, story 6 — the trailing stop, the club's rule.
	'trailing-stop'
] as const;
export type Term = (typeof TERMS)[number];

/** Every help of the study and of the studies list, by its catalogue key, and the term its bubble links to. */
export const HELP_TERMS: Record<string, Term> = {
	'help-chart-axes': 'semi-log',
	'help-add-year': 'ten-years',
	'help-figure-sales': 'sales',
	'help-figure-eps': 'eps',
	'help-figure-high-price': 'high-low-price',
	'help-figure-low-price': 'high-low-price',
	'help-figure-dividend-per-share': 'dividend',
	'help-figure-pre-tax-profit': 'pre-tax-margin',
	'help-figure-book-value-per-share': 'book-value',
	'help-j-projected-sales-growth-pct': 'growth-rate',
	'help-j-projected-eps-growth-pct': 'growth-rate',
	'help-j-estimated-high-eps': 'estimated-eps',
	'help-j-estimated-low-eps': 'estimated-eps',
	'help-j-judged-avg-high-pe': 'high-low-pe',
	'help-j-judged-avg-low-pe': 'high-low-pe',
	'help-j-recent-severe-low': 'forecast-low-options',
	'help-j-present-full-year-dividend': 'dividend-yield',
	'help-j-forecast-low-option': 'forecast-low-options',
	'help-j-excluded-years': 'excluded-year',
	'help-j-projection-start': 'projection-start',
	'help-j-rationale': 'rationale',
	// Story 3.13 — the columns of the studies list.
	'help-studies-zone': 'zones',
	'help-studies-range': 'range-position',
	'help-studies-ratio': 'upside-downside',
	'help-studies-eps-growth': 'growth-rate',
	'help-studies-return': 'total-return',
	'help-studies-price-date': 'price-date',
	'help-studies-editor': 'edit-hand',
	// Shared studies, story 14 — archiving a study and bringing it back.
	'help-show-archived': 'archived-study',
	'help-study-archive': 'archived-study',
	'help-study-bring-back': 'archived-study',
	// Shared studies, story 16 — deleting a study.
	'help-study-delete': 'study-deletion',
	// Epic 5, story 1 — the Portfolio page.
	'help-portfolio-bank-account': 'bank-account',
	'help-portfolio-cash-chf': 'cash-in-chf',
	'help-portfolio-negative': 'negative-cash',
	'help-portfolio-reversal': 'reversal',
	// Epic 5, story 2 — buys and sells.
	'help-portfolio-average': 'average-cost',
	'help-portfolio-cost-chf': 'cost-in-chf',
	'help-portfolio-settled': 'settled-amount',
	'help-portfolio-rate': 'typed-rate',
	// Epic 5, story 3 — opening balances.
	'help-portfolio-opening': 'opening-balance',
	// Epic 5, story 4 — market value, gains and weights.
	'help-portfolio-close': 'price-date',
	'help-portfolio-value': 'market-value',
	'help-portfolio-gain': 'unrealised-gain',
	'help-portfolio-weight': 'weight',
	'help-portfolio-zone': 'zones',
	'help-portfolio-incomplete': 'incomplete-total',
	// Epic 5, story 9 — the value over time.
	'help-portfolio-gain-now': 'portfolio-gain',
	'help-portfolio-return': 'time-weighted-return',
	'help-portfolio-chart': 'net-contributions',
	// Epic 5, story 5 — dividends, fees and other income.
	'help-portfolio-dividends': 'net-dividends',
	'help-portfolio-withheld': 'withholding-tax',
	'help-portfolio-refund': 'withholding-tax',
	// Epic 5, story 6 — the trailing stop.
	'help-portfolio-stop': 'trailing-stop'
};

/** The address of a term on the glossary page; without a term, the page itself (a help without one
 * fails `tests/unit/glossary.test.ts`). */
export const glossaryHref = (term: Term | undefined) => (term ? `/glossary#${term}` : '/glossary');

/**
 * The abbreviations that the study shows. `spell`: a help text that uses one spells it out in the
 * sentence where it first stands (E03-REQ-159); otherwise the help links to its term. `spoken`: a
 * screen reader hears the full form after it; an option (a)–(d) shows its full form on hover only,
 * since every line of the page that shows one names the option in words right after it.
 */
export const ABBREVIATIONS = [
	{ code: 'eps', term: 'eps', spell: true, spoken: true },
	{ code: 'pe', term: 'pe', spell: true, spoken: true },
	{ code: 'ttm', term: 'ttm', spell: true, spoken: true },
	{ code: 'div', term: 'dividend', spell: true, spoken: true },
	{ code: 'naic', term: 'naic', spell: false, spoken: true },
	{ code: 'option-a', term: 'forecast-low-options', spell: false, spoken: false },
	{ code: 'option-b', term: 'forecast-low-options', spell: false, spoken: false },
	{ code: 'option-c', term: 'forecast-low-options', spell: false, spoken: false },
	{ code: 'option-d', term: 'forecast-low-options', spell: false, spoken: false }
] as const satisfies readonly { code: string; term: Term; spell: boolean; spoken: boolean }[];

/** An abbreviation in one language: as shown, its full form, and whether a screen reader hears it. */
export type Shown = { short: string; full: string; spoken?: boolean };

/** A piece of a text: plain words, or an abbreviation with its full form. */
export type Part = { text: string; full?: string; spoken?: boolean };

const escape = (s: string) => s.replace(/[.*+?^${}()|[\]\\/]/g, '\\$&');

/**
 * Where an abbreviation stands as a word of its own in `text`: not inside a longer word
 * ("EPS" in "EPSILON", "C/B" in "C/BX"). Letters, digits and "/" around it make it part of a word.
 */
function pattern(shown: readonly Shown[]): RegExp | null {
	const shorts = [...new Set(shown.map((a) => a.short))].sort((a, b) => b.length - a.length);
	if (shorts.length === 0) return null;
	return new RegExp(`(?<![\\p{L}\\p{N}/])(?:${shorts.map(escape).join('|')})(?![\\p{L}\\p{N}/])`, 'gu');
}

/** A text cut at its abbreviations, each one with its full form; the rest stays as it is. */
export function abbreviated(text: string, shown: readonly Shown[]): Part[] {
	const found = pattern(shown);
	if (!found) return [{ text }];
	const parts: Part[] = [];
	let at = 0;
	for (const match of text.matchAll(found)) {
		const start = match.index!;
		if (start > at) parts.push({ text: text.slice(at, start) });
		const one = shown.find((a) => a.short === match[0])!;
		parts.push({ text: match[0], full: one.full, spoken: one.spoken ?? true });
		at = start + match[0].length;
	}
	if (at < text.length) parts.push({ text: text.slice(at) });
	return parts;
}

/** The abbreviations of `shown` that `text` uses, each once, in the order of their first use. */
export function usedIn(text: string, shown: readonly Shown[]): { shown: Shown; at: number }[] {
	const found = pattern(shown);
	if (!found) return [];
	const seen = new Map<string, number>();
	for (const match of text.matchAll(found)) if (!seen.has(match[0])) seen.set(match[0], match.index!);
	return [...seen].map(([short, at]) => ({ shown: shown.find((a) => a.short === short)!, at }));
}

/** The full forms of the abbreviations of `text`, as one line ("EPS: earnings per share"), for a
 * place that cannot mark them one by one, such as the title of a chart's axis. */
export function expansions(text: string, shown: readonly Shown[]): string {
	return usedIn(text, shown)
		.map((u) => `${u.shown.short}: ${u.shown.full}`)
		.join(' · ');
}

/** The context key of a section of abbreviations (`TermsScope`). */
export const TERMS_SCOPE = Symbol('terms-scope');
/** The abbreviations spoken in a section: each short form, with the `Terms` that speaks it. */
export type Spoken = Map<string, symbol>;
