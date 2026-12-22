// Story 3.13 — the studies list shows, at today's price, which security deserves a look. Anna
// (studies level, French, number format `1 234,56`) creates the study of JMP.SW from the stand-in,
// whose sales and EPS of 2024 are suspicious, corrects the sales with a value still far from 2023,
// which needs no « Exact » (E03-REQ-185), confirms the EPS of EODHD with « Exact » and validates. She moves the typed price of Example Hand AG, validated by
// `validation.test.ts`, above the forecast high and below the forecast low (E03-REQ-186), then
// gives it back. The list: the default sort, sorting by company, by total return and by position,
// `aria-sort`, the sort kept for the session, the clock of CUT.SW (always stale, its last session
// 30.11.2026), the renamed column and its help, and the list and the study page in agreement.
// Nothing here depends on the day or the hour: the stand-in prices are dated D−2 and D−1.
import { expect, test, type Locator, type Page } from '@playwright/test';
import { expectSoundPage, failOnErrors, PASSWORD, signIn } from './page';

/** Do something that sends one change, and wait until the server answered and the page says so. */
async function saving(page: Page, action: () => Promise<void>, path = /\/entries$/) {
	const answered = page.waitForResponse((r) => path.test(r.url()));
	await action();
	expect((await answered).status()).toBe(200);
	await expect(page.getByText(/^Enregistré à \d\d:\d\d$/)).toBeVisible();
}

async function studies(page: Page) {
	await page.getByRole('navigation').getByRole('link', { name: 'Études' }).click();
	await expect(page.getByRole('heading', { level: 1 })).toHaveText('Études');
}

/** The cells of the table, by column: their index after the row header. */
const CELL = {
	zone: 0,
	range: 1,
	ratio: 2,
	return: 3,
	growth: 4,
	price: 5,
	editor: 9
} as const;

const rows = (page: Page) =>
	page
		.getByRole('table')
		.getByRole('row')
		.filter({ has: page.getByRole('rowheader') });
const row = (page: Page, name: string) => rows(page).filter({ hasText: name });
const header = (page: Page, column: string) => page.locator(`th[data-column="${column}"]`);
const sortButton = (page: Page, column: string) => header(page, column).getByRole('button').first();

/** A figure of a cell as a number (« 12,3 % », « ∞ »), `null` for « — ». */
function figure(text: string): number | null {
	const t = text.trim();
	if (t === '—') return null;
	if (t === '∞') return Number.POSITIVE_INFINITY;
	if (t.startsWith('Sous le prix bas prévu')) return Number.NEGATIVE_INFINITY;
	if (t.startsWith('Au-dessus du prix haut prévu')) return Number.POSITIVE_INFINITY;
	return Number(
		t
			.replace(/[\s\u202f]/g, '')
			.replace(/%.*$/, '')
			.replace(',', '.')
	);
}

async function columnTexts(page: Page, index: number): Promise<string[]> {
	return rows(page)
		.locator('td')
		.evaluateAll(
			(cells, i) => cells.filter((_, n) => n % 11 === i).map((c) => (c as HTMLElement).innerText),
			index
		);
}

/** The values are ordered, those without one last. */
function expectOrdered(values: (number | null)[], direction: 'ascending' | 'descending') {
	const present = values.filter((v) => v !== null) as number[];
	const firstNone = values.indexOf(null);
	if (firstNone >= 0) expect(values.slice(firstNone).every((v) => v === null)).toBe(true);
	const sortedCopy = [...present].sort((a, b) => (direction === 'ascending' ? a - b : b - a));
	expect(present).toEqual(sortedCopy);
}

/** The zone, ratio and return of a row, as the study page must say them too. */
async function rowFigures(line: Locator) {
	const cells = line.getByRole('cell');
	return {
		zone: (await cells.nth(CELL.zone).innerText()).trim(),
		ratio: (await cells.nth(CELL.ratio).innerText()).trim(),
		total: (await cells.nth(CELL.return).innerText()).trim(),
		range:
			(await cells
				.nth(CELL.range)
				.locator('[role="img"], [data-range]')
				.first()
				.getAttribute('aria-label')) ?? (await cells.nth(CELL.range).innerText()).trim()
	};
}

test.afterEach(async ({ page }) => {
	// Shared state: no lock left behind, and the sort of this session forgotten.
	const finish = page.getByRole('button', { name: 'Terminer la modification' });
	if (await finish.isVisible().catch(() => false)) await finish.click();
	await page.evaluate(() => sessionStorage.clear()).catch(() => undefined);
});

test('a typed correction counts as checked, and the list reads the validation at today’s price', async ({
	page
}) => {
	test.setTimeout(180_000);
	failOnErrors(page);
	await page.setViewportSize({ width: 1400, height: 900 });
	await page.goto('/');
	await signIn(page, 'Anna', PASSWORD);

	// E03-REQ-185 — the study of JMP.SW: its sales (+107 %) and its EPS (+124 %) of 2024
	// are suspicious.
	await studies(page);
	await page.getByRole('link', { name: 'Nouvelle étude' }).click();
	const fromFetch = page.getByRole('region', {
		name: "À partir des données d'EODHD"
	});
	await fromFetch.getByLabel('Symbole avec le suffixe de sa bourse').fill('JMP.SW');
	await fromFetch.getByRole('button', { name: 'Chercher la société' }).click();
	await fromFetch.getByRole('button', { name: "Créer l'étude" }).click({ timeout: 30_000 });
	await expect(page.getByRole('heading', { level: 1 })).toHaveText('Example Jump SA');
	const study = page.url();
	await page.getByRole('button', { name: 'Modifier' }).click();
	const blockers = page.getByRole('list', {
		name: /^Avant de valider \(\d+\) :$/
	});
	const item = blockers.getByRole('button', { name: 'Chiffres suspects : 2' });
	await expect(item).toBeVisible();
	await item.click();
	const panel = page.getByRole('region', {
		name: 'Vérifier un chiffre suspect'
	});
	const reason = panel.locator('[data-reason]');
	await expect(reason).toHaveText(/^Ventes 2024 : \+?106,9 % depuis 2023$/);
	await expect(panel.locator('[data-position]')).toHaveText('1 sur 2');
	// « Corriger » with 9500: still +63,8 % from 5800, yet checked by its author; no « Exact ». The
	// panel moves on to the next figure.
	await panel.getByRole('button', { name: 'Corriger' }).click();
	const field = page.getByRole('textbox', { name: 'Ventes 2024', exact: true });
	await field.fill('9500');
	await saving(page, () => page.keyboard.press('Enter'));
	await expect(reason).toHaveText(/^Bénéfice par action 2024 : \+?124,1 % depuis 2023$/);
	await expect(panel.locator('[data-position]')).toHaveText('2 sur 2');
	await expect(blockers.getByRole('button', { name: 'Chiffres suspects : 1' })).toBeVisible();
	await expect(page.locator('#cell-2024-sales [data-typed-mark]')).toHaveCount(1);
	// « Exact » on a figure of EODHD that is there: checked, its value and its source unchanged.
	await panel.getByRole('button', { name: 'Exact' }).click();
	await expect(panel.locator('[data-none-left]')).toHaveText('Il ne reste aucun chiffre suspect.');
	await expect(blockers.getByRole('button', { name: /^Chiffres suspects/ })).toHaveCount(0);
	await expect(page.locator('[data-suspicious-mark]')).toHaveCount(0);
	await expect(page.locator('#cell-2024-eps')).toHaveAccessibleName(
		/^13,00 \(Bénéfice par action 2024, d'EODHD, validé\)$/
	);
	await expect(page.locator('#cell-2024-eps [data-typed-mark]')).toHaveCount(0);
	await panel.getByRole('button', { name: 'Fermer' }).click();
	// The judgments: a range from 10 × 5 = 50 to 20 × 12 = 240; the price, 60, in the buy zone.
	for (const [label, value] of [
		['C/B moyen haut', '20'],
		['C/B moyen bas', '10'],
		['Bénéfice par action estimé haut', '12'],
		['Bénéfice par action estimé bas', '5'],
		['Croissance estimée du bénéfice par action, % par an', '10'],
		['Croissance estimée des ventes, % par an', '8']
	] as const) {
		await page.getByLabel(label, { exact: true }).fill(value);
		await saving(page, () => page.keyboard.press('Enter'));
	}
	await page.getByLabel('Justification', { exact: true }).fill('Croissance régulière.');
	await saving(page, () => page.keyboard.press('Tab'));
	await expect(page.getByText("Rien n'empêche la validation.")).toBeVisible();
	const validate = page.getByRole('button', { name: 'Valider' });
	await expect(validate).toBeEnabled();
	await saving(page, () => validate.click(), /\/validation$/);
	await expect(page.locator('#cell-2024-sales [data-typed-mark]')).toHaveCount(1);
	// E03-REQ-183, 186 — the validation at today's price on the study page.
	const bar = page.getByRole('region', { name: "Verdict de l'étude" });
	// Unchanged since: the bar says it once, without the line of a changed study.
	await expect(bar.locator('[data-position]')).toHaveText("Zone d'achat");
	await expect(bar.locator('[data-at-price-text]')).toHaveCount(0);
	await expect(bar.locator('[data-current-judgments]')).toHaveCount(0);
	await expect(bar.locator('[data-at-price]').getByRole('img')).toHaveAccessibleName(
		"5,3 % de la fourchette · Zone d'achat"
	);
	await page.getByRole('button', { name: 'Terminer la modification' }).click();

	// E03-REQ-186 — Example Hand AG: its typed price above the forecast high, then below the low.
	await studies(page);
	await page.getByRole('link', { name: 'Example Hand AG' }).click();
	await expect(page.getByRole('heading', { level: 1 })).toHaveText('Example Hand AG');
	await page.getByRole('button', { name: 'Modifier' }).click();
	await page.getByLabel('Saisir le cours').fill('10000');
	await saving(page, () => page.keyboard.press('Enter'));
	const handBar = page
		.getByRole('region', { name: "Verdict de l'étude" })
		.locator('[data-at-price]');
	await expect(handBar.getByRole('img')).toHaveAccessibleName('Au-dessus du prix haut prévu');
	// The marker is held at the right end.
	await expect(handBar.locator('[data-marker]')).toHaveAttribute('style', /left: 100%/);
	await page.getByRole('button', { name: 'Terminer la modification' }).click();
	await studies(page);
	const handRow = row(page, 'Example Hand AG');
	await expect(handRow.getByRole('cell').nth(CELL.range).getByRole('img')).toHaveAccessibleName(
		'Au-dessus du prix haut prévu'
	);
	await expect(handRow.getByRole('cell').nth(CELL.zone)).toHaveText('Au-dessus du prix haut prévu');
	await page.getByRole('link', { name: 'Example Hand AG' }).click();
	await expect(page.getByRole('heading', { level: 1 })).toHaveText('Example Hand AG');
	await page.getByRole('button', { name: 'Modifier' }).click();
	await page.getByLabel('Saisir le cours').fill('1');
	await saving(page, () => page.keyboard.press('Enter'));
	await expect(handBar.getByRole('img')).toHaveAccessibleName('Sous le prix bas prévu');
	// Below the forecast low: the marker at the left end, and an arrow outside the bar.
	await expect(handBar.locator('[data-range="below"] [data-arrow]')).toBeVisible();
	await expect(handBar.locator('[data-marker]')).toHaveAttribute('style', /left: 0%/);
	await page.getByRole('button', { name: 'Terminer la modification' }).click();
	await studies(page);
	await expect(handRow.getByRole('cell').nth(CELL.range).getByRole('img')).toHaveAccessibleName(
		'Sous le prix bas prévu'
	);
	await expect(handRow.locator('[data-to-review]')).toHaveText('Prévision à revoir');
	const zoneHelp = header(page, 'zone').getByRole('button', { name: 'Aide : Zone' });
	await zoneHelp.focus();
	await expect(
		page.getByRole('tooltip').filter({ hasText: "demande alors une révision de l'étude" })
	).toBeVisible();
	await page.keyboard.press('Escape');
	// E03-REQ-186 — by position, low to high: the price below the forecast low first.
	await sortButton(page, 'range').click();
	await expect(header(page, 'range')).toHaveAttribute('aria-sort', 'ascending');
	await expect(rows(page).first()).toContainText('Example Hand AG');
	expectOrdered((await columnTexts(page, CELL.range)).map(figure), 'ascending');
	// Its price given back, for the tests that follow.
	await page.getByRole('link', { name: 'Example Hand AG' }).click();
	await expect(page.getByRole('heading', { level: 1 })).toHaveText('Example Hand AG');
	await page.getByRole('button', { name: 'Modifier' }).click();
	await page.getByLabel('Saisir le cours').fill('100');
	await saving(page, () => page.keyboard.press('Enter'));
	await page.getByRole('button', { name: 'Terminer la modification' }).click();
	await page.evaluate(() => sessionStorage.clear());

	// E03-REQ-177 — by default, the highest total return first, the rows without one last.
	await studies(page);
	await expect(header(page, 'return')).toHaveAttribute('aria-sort', 'descending');
	await expect(header(page, 'company')).toHaveAttribute('aria-sort', 'none');
	expectOrdered((await columnTexts(page, CELL.return)).map(figure), 'descending');
	// At 1280 px, every column stands in view: nothing scrolls sideways (review of #342).
	await page.setViewportSize({ width: 1280, height: 900 });
	const cells = rows(page).locator(`td:nth-of-type(${CELL.return + 1})`);
	for (let i = 0; i < (await cells.count()); i += 1) {
		const box = (await cells.nth(i).boundingBox())!;
		expect(box.x).toBeGreaterThanOrEqual(0);
		expect(box.x + box.width).toBeLessThanOrEqual(1280);
	}
	const sideways = () =>
		page
			.locator('[data-studies-table]')
			.evaluate((t) => [t.scrollWidth - t.clientWidth, t.scrollLeft]);
	expect(await sideways()).toEqual([0, 0]);
	expect(await page.evaluate(() => document.documentElement.scrollWidth)).toBeLessThanOrEqual(1280);
	// The headers line up (owner's trial of 0.1.0-rc.4): the sort buttons end on one line, the helps
	// stand on the next, and each button's edge is on the text of its column, at the right for a
	// number.
	const headers = await page.locator('[data-studies-table] table').evaluate((table) => {
		const th = [...table.querySelectorAll('thead th')] as HTMLElement[];
		const td = [...table.querySelectorAll('tbody tr:first-child > *')] as HTMLElement[];
		const edge = (cell: HTMLElement, right: boolean) => {
			const box = cell.getBoundingClientRect();
			const style = getComputedStyle(cell);
			return right
				? box.right - parseFloat(style.paddingRight)
				: box.left + parseFloat(style.paddingLeft);
		};
		return th.map((h, i) => {
			const button = h.querySelector('button')!.getBoundingClientRect();
			const right = getComputedStyle(h).textAlign === 'right';
			return {
				column: h.dataset.column,
				bottom: Math.round(button.bottom),
				help: Math.round(h.querySelector('[data-help-row]')!.getBoundingClientRect().top),
				offset: Math.abs((right ? button.right : button.left) - edge(td[i]!, right)),
				right
			};
		});
	});
	expect(new Set(headers.map((h) => h.bottom)).size).toBe(1);
	expect(new Set(headers.map((h) => h.help)).size).toBe(1);
	for (const h of headers) expect(h.offset, h.column).toBeLessThanOrEqual(1);
	expect(headers.filter((h) => h.right).map((h) => h.column)).toEqual([
		'ratio',
		'return',
		'eps_growth',
		'notes'
	]);
	// Sorted by any column, in French and in English, the table still holds: the arrow of the order
	// stands in the row of the helps, never in the button, whose words stay put.
	const columns = await page
		.locator('[data-studies-table] thead th')
		.evaluateAll((all) => all.map((h) => (h as HTMLElement).dataset.column!));
	expect(columns).toHaveLength(12);
	for (const language of ['en', 'fr']) {
		await page.locator('header select').selectOption(language);
		await expect(page.locator('html')).toHaveAttribute('lang', language);
		for (const column of columns) {
			const words = await sortButton(page, column).innerText();
			await sortButton(page, column).click();
			await expect(header(page, column)).not.toHaveAttribute('aria-sort', 'none');
			await expect(header(page, column).locator('[data-sort-arrow]')).toBeVisible();
			await expect(page.locator('[data-sort-arrow]')).toHaveCount(1);
			expect(await sortButton(page, column).innerText(), column).toBe(words);
			expect(await sideways(), `${language}, ${column}`).toEqual([0, 0]);
		}
	}
	// The default order back, for what follows.
	await page.evaluate(() => sessionStorage.clear());
	await page.reload();
	await expect(header(page, 'return')).toHaveAttribute('aria-sort', 'descending');
	// Narrower, the table scrolls beside the company, which stays.
	await page.setViewportSize({ width: 800, height: 900 });
	const companyCell = rows(page).first().getByRole('rowheader');
	const at = (await companyCell.boundingBox())!.x;
	await page.locator('[data-studies-table]').evaluate((t) => (t.scrollLeft = 200));
	expect((await sideways())[1]).toBe(200);
	// To the border's own pixel.
	expect(Math.abs((await companyCell.boundingBox())!.x - at)).toBeLessThanOrEqual(1);
	await page.setViewportSize({ width: 1400, height: 900 });
	// E03-REQ-176 — the header turns the order; sorted by total return, lowest first.
	await sortButton(page, 'return').click();
	await expect(header(page, 'return')).toHaveAttribute('aria-sort', 'ascending');
	expectOrdered((await columnTexts(page, CELL.return)).map(figure), 'ascending');

	// E03-REQ-178 — by company, in the order of the language, then back.
	await sortButton(page, 'company').click();
	await expect(header(page, 'company')).toHaveAttribute('aria-sort', 'ascending');
	await expect(header(page, 'return')).toHaveAttribute('aria-sort', 'none');
	const names = async () => rows(page).getByRole('rowheader').allInnerTexts();
	const collator = new Intl.Collator('fr', {
		sensitivity: 'base',
		numeric: true
	});
	const ascending = (await names()).map((n) => n.trim());
	expect(ascending).toEqual([...ascending].sort(collator.compare));
	await sortButton(page, 'company').click();
	await expect(header(page, 'company')).toHaveAttribute('aria-sort', 'descending');
	expect((await names()).map((n) => n.trim())).toEqual([...ascending].reverse());
	// E03-REQ-179 — kept for the session: away and back, the same order.
	await page.getByRole('navigation').getByRole('link', { name: 'Liste de suivi' }).click();
	await studies(page);
	await expect(header(page, 'company')).toHaveAttribute('aria-sort', 'descending');

	// E03-REQ-181 — « Modifiée par », with its help.
	await expect(sortButton(page, 'editor')).toHaveAccessibleName('Modifiée par');
	const editorHelp = header(page, 'editor').getByRole('button', {
		name: 'Aide : Modifiée par'
	});
	await editorHelp.focus();
	await expect(
		page.getByRole('tooltip').filter({ hasText: '15 minutes sans saisie' })
	).toBeVisible();
	await page.keyboard.press('Escape');

	// E03-REQ-180 — CUT.SW, stale: a clock before its name, reached by the keyboard, with its
	// words in a tooltip; no zone, as it was never validated.
	const clock = row(page, 'Cut Example SA').locator('[data-stale-clock]');
	await expect(clock).toHaveAccessibleName('Cours du 30.11.2026, périmé');
	// From the company link, the clock is the element before it in the order of the keyboard.
	await row(page, 'Cut Example SA').getByRole('link', { name: 'Cut Example SA' }).focus();
	await page.keyboard.press('Shift+Tab');
	await expect(clock).toBeFocused();
	const tip = row(page, 'Cut Example SA').locator('[data-stale-tip]');
	await expect(tip).toBeVisible();
	await expect(tip).toHaveText('Cours du 30.11.2026, périmé');
	// The focus may scroll the page to the clock: the tooltip stays.
	await page.evaluate(() => window.dispatchEvent(new Event('scroll')));
	await expect(tip).toBeVisible();
	await page.keyboard.press('Escape');
	await expect(tip).toBeHidden();
	// A click (as a touch) shows it; under the pointer alone, Escape closes it too.
	await clock.blur();
	await clock.click();
	await expect(tip).toBeVisible();
	await clock.blur();
	await expect(tip).toBeHidden();
	// A touch elsewhere closes it too; its target is 24 px.
	await clock.click();
	await expect(tip).toBeVisible();
	await page.getByRole('heading', { level: 1 }).click();
	await expect(tip).toBeHidden();
	const target = (await clock.boundingBox())!;
	expect(Math.min(target.width, target.height)).toBeGreaterThanOrEqual(24);
	await page.mouse.move(0, 0);
	await clock.hover();
	await expect(tip).toBeVisible();
	await tip.hover();
	await page.waitForTimeout(300); // longer than the delay after which it would close
	await expect(tip).toBeVisible();
	await page.keyboard.press('Escape');
	await expect(tip).toBeHidden();
	await page.mouse.move(0, 0);
	await expect(row(page, 'Cut Example SA').getByRole('cell').nth(CELL.price)).toHaveText(
		'30.11.2026 (périmé)'
	);
	await expect(row(page, 'Cut Example SA').getByRole('cell').nth(CELL.zone)).toHaveText('—');
	// No row colour: the rows of CUT.SW and of JMP.SW have the same background.
	const background = (name: string) =>
		row(page, name).evaluate((r) => getComputedStyle(r).backgroundColor);
	expect(await background('Cut Example SA')).toBe(await background('Example Jump SA'));
	await expectSoundPage(page);

	// E03-REQ-183 — the list and the study page agree for JMP.SW.
	const jump = await rowFigures(row(page, 'Example Jump SA'));
	expect(jump.zone).toBe("Zone d'achat");
	expect(jump.range).toBe("5,3 % de la fourchette · Zone d'achat");
	await expect(row(page, 'Example Jump SA').getByRole('cell').nth(CELL.growth)).toHaveText(
		'10,0 %'
	);
	await page.goto(study);
	const said = page.getByRole('region', { name: "Verdict de l'étude" });
	await expect(said.locator('[data-position]')).toHaveText(jump.zone);
	await expect(said).toContainText(`Hausse/baisse ${jump.ratio}`);
	await expect(said).toContainText(`Rendement prévu ${jump.total} par an`);
	await expect(said.locator('[data-at-price]').getByRole('img')).toHaveAccessibleName(jump.range);
});
