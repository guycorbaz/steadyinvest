// Story 3.12 — every term of the study is explained in plain words. The help texts stand on their
// own, the abbreviations carry their full form, the glossary has every term in both languages, and
// the appendix of the user manual is the same glossary: `npm run glossary` writes it again from the
// English catalogue, and this test fails while it differs.
import { FluentBundle, FluentResource } from '@fluent/bundle';
import { globSync, readFileSync, writeFileSync } from 'node:fs';
import { expect, test } from 'vitest';
import {
	ABBREVIATIONS,
	abbreviated,
	expansions,
	HELP_TERMS,
	TERMS,
	usedIn,
	type Shown
} from '../../src/lib/glossary.ts';

const LANGUAGES = ['en', 'fr'] as const;
type Language = (typeof LANGUAGES)[number];

function catalogue(language: Language) {
	const source = readFileSync(`../locales/${language}/app.ftl`, 'utf8');
	const bundle = new FluentBundle(language, { useIsolating: false });
	bundle.addResource(new FluentResource(source));
	const ids = new FluentResource(source).body.map((m) => m.id);
	const text = (id: string) => {
		const message = bundle.getMessage(id);
		if (!message?.value) throw new Error(`${language}: no text for ${id}`);
		return bundle.formatPattern(message.value);
	};
	return { ids, has: (id: string) => bundle.hasMessage(id), text };
}
const catalogues = { en: catalogue('en'), fr: catalogue('fr') };

const shown = (language: Language): Shown[] =>
	ABBREVIATIONS.map((a) => ({
		short: catalogues[language].text(`abbr-${a.code}`),
		full: catalogues[language].text(`abbr-${a.code}-full`),
		spoken: a.spoken
	}));

/** The sentences of a text: a stop, then a space, then a capital or an option such as "(a)". */
const sentences = (text: string) => text.split(/(?<=[.!?])\s+(?=[\p{Lu}(])/u);

test('E03-REQ-169 — every help has its key in both languages and a glossary term, and the reverse', () => {
	const keys = Object.keys(HELP_TERMS);
	for (const language of LANGUAGES) {
		expect(keys.filter((id) => !catalogues[language].has(id)), language).toEqual([]);
		const inCatalogue = catalogues[language].ids.filter((id) => id.startsWith('help-') && id !== 'help-of');
		expect(inCatalogue.filter((id) => !(id in HELP_TERMS)), language).toEqual([]);
	}
	expect(Object.values(HELP_TERMS).filter((term) => !TERMS.includes(term))).toEqual([]);
});

test('E03-REQ-159, 169 — a help spells out each abbreviation in the sentence of its first use', () => {
	const found: string[] = [];
	for (const language of LANGUAGES) {
		const spelled = shown(language).filter((_, i) => ABBREVIATIONS[i]!.spell);
		for (const id of Object.keys(HELP_TERMS)) {
			const text = catalogues[language].text(id);
			// Each sentence with its start in the text: « ; » joins two clauses of one sentence.
			let from = 0;
			const parts = sentences(text).map((sentence) => {
				const start = text.indexOf(sentence, from);
				from = start + sentence.length;
				return { start, sentence };
			});
			for (const { shown: abbreviation, at } of usedIn(text, spelled)) {
				const sentence = parts.findLast((p) => p.start <= at)!.sentence.toLowerCase();
				if (!sentence.includes(abbreviation.full.toLowerCase()))
					found.push(`${language} ${id}: ${abbreviation.short} without "${abbreviation.full}"`);
			}
		}
	}
	expect(found).toEqual([]);
});

test('E03-REQ-160 — a help holds at most four sentences', () => {
	for (const language of LANGUAGES)
		for (const id of Object.keys(HELP_TERMS)) {
			const count = sentences(catalogues[language].text(id)).length;
			expect(count, `${language} ${id}`).toBeLessThanOrEqual(4);
		}
});

test('E03-REQ-166, 169 — every term of the glossary in both languages, one to three sentences', () => {
	for (const language of LANGUAGES) {
		const { ids, has, text } = catalogues[language];
		for (const term of TERMS) {
			expect(has(`glossary-${term}`), `${language} glossary-${term}`).toBe(true);
			const count = sentences(text(`glossary-${term}-text`)).length;
			expect(count, `${language} glossary-${term}-text`).toBeGreaterThanOrEqual(1);
			expect(count, `${language} glossary-${term}-text`).toBeLessThanOrEqual(3);
		}
		// No term in the catalogue that the page leaves out.
		const page = new Set(['link', 'title', 'intro', 'contents']);
		const listed = ids
			.filter((id) => id.startsWith('glossary-'))
			.map((id) => id.slice('glossary-'.length).replace(/-text$/, ''))
			.filter((id) => !page.has(id));
		expect(listed.filter((id) => !(TERMS as readonly string[]).includes(id)), language).toEqual([]);
	}
	// The terms that the owner listed (2026-12-21), and those found beside them.
	expect(TERMS).toEqual(
		expect.arrayContaining([
			'eps', 'pe', 'high-low-pe', 'average-pe', 'current-pe', 'dividend-yield', 'payout',
			'pre-tax-margin', 'return-on-equity', 'book-value', 'growth-rate', 'trend-line', 'semi-log',
			'horizon', 'ttm', 'forecast-prices', 'forecast-low-options', 'upside-downside', 'zones',
			'total-return', 'split', 'suspicious-figure', 'typed-figure'
		])
	);
});

test('E03-REQ-167 — the tables keep « C/B », and the glossary says « aussi appelé PER »', () => {
	const fr = catalogues.fr;
	expect(fr.text('study-s3-average-pe')).toContain('C/B');
	expect(fr.text('abbr-pe')).toBe('C/B');
	expect(`${fr.text('glossary-pe')} ${fr.text('glossary-pe-text')}`).toContain('aussi appelé PER');
});

test('E03-REQ-163 — every abbreviation has its full form in both languages', () => {
	for (const language of LANGUAGES)
		for (const { code } of ABBREVIATIONS) {
			expect(catalogues[language].has(`abbr-${code}`), `${language} abbr-${code}`).toBe(true);
			expect(catalogues[language].has(`abbr-${code}-full`), `${language} abbr-${code}-full`).toBe(true);
		}
});

test('E03-REQ-163 — a text is cut at its abbreviations, and only at whole ones', () => {
	const fr = shown('fr');
	expect(abbreviated(catalogues.fr.text('study-s3-c'), fr)).toEqual([
		{ text: 'C · ' },
		{ text: 'BPA', full: 'bénéfice par action', spoken: true }
	]);
	expect(abbreviated('C/B haut 18,5 × BPA estimé haut', fr).filter((p) => p.full)).toEqual([
		{ text: 'C/B', full: 'cours ÷ bénéfice par action', spoken: true },
		{ text: 'BPA', full: 'bénéfice par action', spoken: true }
	]);
	expect(abbreviated('BPAS, XC/B, C/BX and (ab)', fr)).toEqual([{ text: 'BPAS, XC/B, C/BX and (ab)' }]);
	expect(abbreviated('F · Div.', shown('en'))).toEqual([
		{ text: 'F · ' },
		{ text: 'Div.', full: 'dividend per share', spoken: true }
	]);
	expect(abbreviated('(c) recent severe low', shown('en'))[0]).toEqual({
		text: '(c)',
		full: 'forecast low price from a recent severe low',
		spoken: false
	});
	expect(abbreviated('(a) low P/E', shown('en')).map((p) => p.text)).toEqual(['(a)', ' low ', 'P/E']);
	expect(expansions('Ventes (millions), BPA et cours', fr)).toBe('BPA: bénéfice par action');
	expect(expansions('Ventes, millions', fr)).toBe('');
});

// One pass, each character once: a backslash written for one is never escaped again.
const special: Record<string, string> = {
	'\\': '\\textbackslash{}',
	'&': '\\&',
	'%': '\\%',
	$: '\\$',
	'#': '\\#',
	_: '\\_',
	'{': '\\{',
	'}': '\\}',
	'~': '\\textasciitilde{}',
	'^': '\\textasciicircum{}',
	'÷': '\\(\\div\\)',
	'×': '\\(\\times\\)',
	'✎': '\\siTyped{}'
};
const tex = (text: string) => text.replace(/[\\&%$#_{}~^÷×✎]/g, (c) => special[c]!);

/** The glossary as a LaTeX appendix, from the English catalogue. */
function appendix(): string {
	const en = catalogues.en;
	const items = TERMS.map(
		(term) =>
			`\\item[{${tex(en.text(`glossary-${term}`))}}]\\label{glossary:${term}} ${tex(en.text(`glossary-${term}-text`))}`
	);
	return [
		'% The glossary of the application, generated from locales/en/app.ftl by `npm run glossary` in',
		'% web/ (story 3.12). Do not edit: web/tests/unit/glossary.test.ts fails while it differs.',
		'\\appendix',
		'\\section{Glossary}\\label{glossary}',
		'',
		`${tex(en.text('glossary-intro'))} The application shows the same terms under \\textbf{Glossary}, in the language of each member.`,
		'',
		'\\begin{description}',
		...items,
		'\\end{description}',
		''
	].join('\n');
}

test('E03-REQ-168 — LaTeX escaping writes each special character once', () => {
	expect(tex('a\\b {c} 5 % & #_ ~^')).toBe(
		'a\\textbackslash{}b \\{c\\} 5 \\% \\& \\#\\_ \\textasciitilde{}\\textasciicircum{}'
	);
	expect(tex('2 ÷ 3 × ✎')).toBe('2 \\(\\div\\) 3 \\(\\times\\) \\siTyped{}');
});

test('E03-REQ-168 — the appendix of the user manual is the glossary of the application', () => {
	const path = '../docs/manual/glossary.tex';
	if (process.env.WRITE_GLOSSARY) writeFileSync(path, appendix());
	expect(readFileSync(path, 'utf8')).toBe(appendix());
	expect(readFileSync('../docs/manual/user-manual.tex', 'utf8')).toContain('\\input{glossary}');
	// Each term once, under its own label, both ways.
	const labels = [...readFileSync(path, 'utf8').matchAll(/\\label\{glossary:([\w-]+)\}/g)].map((m) => m[1]);
	expect(labels).toEqual([...TERMS]);
});

test('E03-REQ-161 — every help is shown by the page: judgments and figures by their name, the rest by its key', () => {
	const pages = globSync('src/**/*.svelte').map((page) => readFileSync(page, 'utf8')).join('\n');
	expect(pages).toContain('`help-j-${field.replaceAll(');
	expect(pages).toContain('`help-figure-${kind.replaceAll(');
	const named = Object.keys(HELP_TERMS).filter((id) => !/^help-(j|figure|studies)-/.test(id));
	expect(named).toEqual([
		'help-chart-axes',
		'help-add-year',
		// Shared studies, story 14 — archiving a study.
		'help-show-archived',
		'help-study-archive',
		'help-study-bring-back',
		// Shared studies, story 16 — deleting a study.
		'help-study-delete',
		// Epic 5, story 1 — the Portfolio page.
		'help-portfolio-bank-account',
		'help-portfolio-cash-chf',
		'help-portfolio-negative',
		'help-portfolio-reversal',
		// Epic 5, story 2 — buys and sells.
		'help-portfolio-average',
		'help-portfolio-cost-chf',
		'help-portfolio-settled',
		'help-portfolio-rate',
		// Epic 5, story 3 — opening balances.
		'help-portfolio-opening',
		// Epic 5, story 4 — market value, gains and weights.
		'help-portfolio-close',
		'help-portfolio-value',
		'help-portfolio-gain',
		'help-portfolio-weight',
		'help-portfolio-zone',
		'help-portfolio-incomplete',
		// Epic 5, story 9 — the value over time.
		'help-portfolio-gain-now',
		'help-portfolio-return',
		'help-portfolio-chart',
		// Epic 5, story 5 — dividends, fees and other income.
		'help-portfolio-dividends',
		'help-portfolio-withheld',
		'help-portfolio-refund',
		// Epic 5, story 6 — the trailing stop.
		'help-portfolio-stop'
	]);
	// A help stands by its key, or in a sortable column of a table as the studies list names them.
	expect(named.filter((id) => !pages.includes(`key="${id}"`) && !pages.includes(`help: '${id}'`))).toEqual([]);
	// Story 3.13 — the helps of the columns of the studies list, each named in its column.
	const columns = Object.keys(HELP_TERMS).filter((id) => id.startsWith('help-studies-'));
	expect(columns.length).toBe(7);
	expect(columns.filter((id) => !pages.includes(`help: '${id}'`))).toEqual([]);
});
