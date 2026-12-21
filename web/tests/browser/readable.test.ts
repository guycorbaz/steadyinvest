// Story 3.11 — the study page reads clearly and is worked on in one place. CNSTR.SW, constructed
// for the stand-in with the sizes of a large company (sales about 90 billion, earnings per share
// about 4, prices about 80 to 130), is studied by Anna (studies level, French, number format
// `1'234.56`, saved by the test). The growth chart fits its axes, one or separate, keeps every
// label apart and moves a line on the right axis; each judgment shows the values the NAIC form
// uses for it; a help bubble opens from the keyboard and closes with Escape; at 390 px the page
// does not scroll sideways.
import { expect, test, type Locator, type Page } from '@playwright/test';
import { expectSoundPage, failOnErrors, PASSWORD, signIn } from './page';

const NAME = 'Constructed Large Figures SA';
/** Anna's number format before the test, saved again after it. */
let formatBefore = '';

type Box = { x: number; y: number; width: number; height: number };

async function boxes(found: Locator): Promise<Box[]> {
	return (await Promise.all((await found.all()).map((one) => one.boundingBox()))).filter(
		(box): box is Box => box != null
	);
}

const meet = (a: Box, b: Box) =>
	a.x < b.x + b.width && b.x < a.x + a.width && a.y < b.y + b.height && b.y < a.y + a.height;

/** E03-REQ-146, 150, 151 — no two labels of the chart touch, whatever their kind. */
async function expectNoLabelMeets(chart: Locator) {
	const all = await boxes(
		chart.locator('[data-tick], [data-year-label], [data-fan-label], [data-axis-title]')
	);
	expect(all.length).toBeGreaterThan(10);
	// None outside the drawing either, sideways or above and below.
	const svg = (await chart.boundingBox())!;
	expect(all.filter((b) => b.x < svg.x || b.x + b.width > svg.x + svg.width)).toEqual([]);
	expect(all.filter((b) => b.y < svg.y || b.y + b.height > svg.y + svg.height)).toEqual([]);
	const met = all.flatMap((a, i) => all.slice(i + 1).filter((b) => meet(a, b)).map((b) => [a, b]));
	expect(met).toEqual([]);
}

/** The height that the boxes cover together, from the highest to the lowest. */
function extent(found: Box[]): number {
	return Math.max(...found.map((b) => b.y + b.height)) - Math.min(...found.map((b) => b.y));
}

/** A tick label of the chart: its value and its height in the drawing (`y` of the text, less 4). */
async function ticks(chart: Locator, side: 'left' | 'right') {
	return Promise.all(
		(await chart.locator(`[data-tick="${side}"]`).all()).map(async (tick) => ({
			value: Number((await tick.textContent())!.replace(/'/g, '')),
			y: Number(await tick.getAttribute('y')) - 4
		}))
	);
}

async function saveFormat(page: Page, chosen: string): Promise<string> {
	await page.getByRole('link', { name: 'Mon compte' }).click();
	const select = page.getByLabel('Format des nombres');
	const before = await select.inputValue();
	await select.selectOption(chosen);
	await page.getByRole('button', { name: 'Enregistrer le format des nombres' }).click();
	await expect(page.getByText('Les nombres suivent désormais ce format.')).toBeVisible();
	return before;
}

// Whatever happened, the later tests meet what they met before: the lock ended, one axis, the format.
test.afterEach(async ({ browser }) => {
	const page = await browser.newPage();
	await page.goto('/');
	await signIn(page, 'Anna', PASSWORD);
	await expect(page.getByRole('navigation')).toBeVisible();
	const answer = await page.request.put('/app/chart-axes', {
		data: { chart_axes: 'one' },
		headers: { origin: new URL(page.url()).origin }
	});
	expect(answer.ok()).toBe(true);
	await page.getByRole('navigation').getByRole('link', { name: 'Études' }).click();
	const study = page.getByRole('link', { name: NAME });
	await page.waitForLoadState('networkidle');
	if ((await study.count()) > 0) {
		await study.click();
		const finish = page.getByRole('button', { name: 'Terminer la modification' });
		await page.waitForLoadState('networkidle');
		if ((await finish.count()) > 0) await finish.click();
	}
	if (formatBefore !== '') await saveFormat(page, formatBefore);
	formatBefore = '';
	await page.close();
});

test('the study of a large company reads clearly, from the chart to the judgments', async ({ page }) => {
	test.setTimeout(150_000);
	failOnErrors(page);
	await page.setViewportSize({ width: 1280, height: 900 });
	await page.goto('/');
	await signIn(page, 'Anna', PASSWORD);
	formatBefore = await saveFormat(page, 'apostrophe');
	await page.getByRole('navigation').getByRole('link', { name: 'Études' }).click();
	await page.getByRole('link', { name: 'Nouvelle étude' }).click();
	const fromFetch = page.getByRole('region', { name: "À partir des données d'EODHD" });
	await fromFetch.getByLabel('Symbole avec le suffixe de sa bourse').fill('CNSTR.SW');
	await fromFetch.getByRole('button', { name: 'Chercher la société' }).click();
	await fromFetch.getByRole('button', { name: "Créer l'étude" }).click({ timeout: 30_000 });
	await expect(page.getByRole('heading', { level: 1 })).toHaveText(NAME);

	// E03-REQ-144 — sales in millions on the chart, its axis title, its legend and its table; the
	// figures grid keeps the published units.
	const growth = page.getByRole('figure', {
		name: 'Ventes, bénéfice par action et cours sur une échelle semi-logarithmique'
	});
	const chart = growth.locator('svg');
	await expect(chart.locator('[data-axis-title="one"]')).toHaveText('Ventes (millions), BPA et cours');
	await expect(growth.locator('[data-chart-legend]')).toContainText('Ventes, millions');
	const values = growth.getByRole('table', { name: /^Valeurs du graphique/ });
	await expect(values.getByRole('row', { name: /^2024 / })).toContainText("91'400");
	await expect(page.locator('#cell-2024-sales')).toContainText("91'400'000'000");
	// E03-REQ-152 — the caption of the hidden table takes no room on screen: the box that holds
	// the table, the caption with it, is one pixel at most and shows nothing outside it.
	const hidden = values.locator('xpath=..');
	expect((await hidden.boundingBox())!.height).toBeLessThanOrEqual(1);
	await expect(hidden).toHaveCSS('overflow', 'hidden');
	await expect(values.locator('caption')).toHaveCount(1);

	// E03-REQ-145, 146, 150, 151 — one axis: fitted on 1-2-5 ticks, no two labels touch, and the
	// series cover most of the plot.
	await expect(growth.getByRole('radio', { name: 'Un axe' })).toBeChecked();
	await expectNoLabelMeets(chart);
	await expect(chart.locator('[data-tick="right"]')).toHaveCount(0);
	const left = await ticks(chart, 'left');
	expect(left.map((t) => t.value).every((v) => /^[125]0*$/.test(String(v)))).toBe(true);
	const svg = (await chart.boundingBox())!;
	const drawn = chart.locator('[data-series], [data-price-bar]');
	expect(extent(await boxes(drawn))).toBeGreaterThan(svg.height / 2);
	const epsOnOne = extent(await boxes(chart.locator('[data-series="eps"]')));

	// E03-REQ-147 to 149 — separate axes: sales on the left, the per-share values on the right, each
	// fitted; the earnings line uses more of the height; the choice survives a reload.
	// A refused choice: the radios show the saved one again and the reason stands beside them.
	await page.route('**/app/chart-axes', (route) =>
		route.fulfill({ status: 500, contentType: 'application/json', body: '{"code":"internal","params":{}}' })
	);
	await growth.getByRole('radio', { name: 'Axes séparés' }).click();
	await expect(growth.locator('[data-axes-refused]')).toContainText(
		"Le choix des axes n'est pas enregistré"
	);
	await expect(growth.getByRole('radio', { name: 'Un axe' })).toBeChecked();
	await expect(chart).toHaveAttribute('data-axes', 'one');
	await page.unroute('**/app/chart-axes');
	await growth.getByRole('radio', { name: 'Axes séparés' }).check();
	await expect(growth.locator('[data-axes-refused]')).toHaveCount(0);
	await expect(chart).toHaveAttribute('data-axes', 'separate');
	await expect(chart.locator('[data-axis-title="sales"]')).toHaveText('Ventes, millions');
	await expect(chart.locator('[data-axis-title="share"]')).toHaveText('BPA et cours');
	await expectNoLabelMeets(chart);
	const right = await ticks(chart, 'right');
	expect(right.length).toBeGreaterThanOrEqual(2);
	expect(Math.max(...right.map((t) => t.value))).toBeLessThan(1000);
	expect(Math.min(...(await ticks(chart, 'left')).map((t) => t.value))).toBeGreaterThanOrEqual(1000);
	expect(extent(await boxes(chart.locator('[data-series="eps"]')))).toBeGreaterThan(2 * epsOnOne);
	// The two axes give a decade the same height: equal slopes are equal growth on either.
	const decade = (found: { value: number; y: number }[]) => {
		const [a, b] = [found[0]!, found.at(-1)!];
		return Math.abs(a.y - b.y) / Math.abs(Math.log10(a.value / b.value));
	};
	expect(decade(await ticks(chart, 'left'))).toBeCloseTo(decade(right), 0);
	await expect(growth.locator('[data-chart-hint]')).toContainText('même hauteur à une décade');
	await page.reload();
	await expect(growth.getByRole('radio', { name: 'Axes séparés' })).toBeChecked();

	// E03-REQ-149 — the earnings growth line dragged on the right axis: the growth it gives is the
	// one that its end shows on that axis.
	await page.getByRole('button', { name: 'Modifier', exact: true }).click();
	const line = page.getByRole('slider', { name: 'Croissance estimée du bénéfice par action, % par an, ligne' });
	const knob = line.locator('circle.knob');
	await knob.evaluate((el) => el.scrollIntoView({ block: 'center' }));
	const box = (await knob.boundingBox())!;
	const saved = page.waitForResponse((r) => /\/entries$/.test(r.url()));
	await page.mouse.move(box.x + box.width / 2, box.y + box.height / 2);
	await page.mouse.down();
	await page.mouse.move(box.x + box.width / 2, box.y + box.height / 2 - 25, { steps: 15 });
	await page.mouse.up();
	expect((await saved).status()).toBe(200);
	const growthNow = Number(await line.getAttribute('aria-valuenow'));
	await expect(
		page.getByLabel('Croissance estimée du bénéfice par action, % par an', { exact: true })
	).toHaveValue(String(growthNow));
	const [startY, endY] = (await line.locator('path.line').getAttribute('d'))!
		.match(/-?\d+(\.\d+)?/g)!
		.map(Number)
		.filter((_, i) => i % 2 === 1);
	const perDecade = decade(right);
	const shown = (Math.pow(10, (startY! - endY!) / perDecade / 5) - 1) * 100;
	expect(Math.abs(shown - growthNow)).toBeLessThan(0.3);
	// With an arrow key the line moves by 0.1 on the same axis, and its field follows.
	const keyed = page.waitForResponse((r) => /\/entries$/.test(r.url()));
	await line.focus();
	await page.keyboard.press('ArrowUp');
	expect((await keyed).status()).toBe(200);
	const afterKey = Number((growthNow + 0.1).toFixed(1));
	await expect(line).toHaveAttribute('aria-valuenow', String(afterKey));
	await expect(
		page.getByLabel('Croissance estimée du bénéfice par action, % par an', { exact: true })
	).toHaveValue(String(afterKey));

	// E03-REQ-153 — beside each judgment, the values that the NAIC form uses for it.
	const reference = (field: string) => page.locator(`[data-ref="${field}"]`);
	await expect(reference('judged_avg_high_pe')).toContainText('C/B moyen haut, section 3 : 27.3');
	await expect(reference('judged_avg_high_pe')).toContainText(
		'C/B haut par année : 2020 : 26.6 · 2021 : 21.2 · 2022 : 37.3 · 2023 : 26.8 · 2024 : 24.3'
	);
	await expect(reference('projected_sales_growth_pct')).toContainText("Ventes 2024 : 91'400 millions");
	await expect(reference('projected_eps_growth_pct')).toContainText('BPA 2024 : 4.16');
	await expect(reference('recent_severe_low')).toContainText('Cours bas par année : 2020 : 90.00');
	await expect(reference('present_full_year_dividend')).toContainText(
		'Dividende par action par année : 2020 : 2.60'
	);
	await expect(reference('forecast_low_option').getByRole('listitem')).toHaveCount(4);

	// E03-REQ-154 — the judgments stay in view while the sections scroll past.
	const judgments = page.locator('[data-judgments]');
	const third = page.locator('#s3-title');
	await third.evaluate((el) => el.scrollIntoView({ block: 'center' }));
	await expect(third).toBeInViewport();
	expect(await page.evaluate(() => window.scrollY)).toBeGreaterThan(1000);
	await expect(judgments).toBeInViewport();

	// E03-REQ-156, 157 — the help of a judgment, from the keyboard: Shift+Tab from its field opens
	// it, the button names it, Escape closes it and the focus stays.
	await page.locator('#j-judged_avg_high_pe').focus();
	await page.keyboard.press('Shift+Tab');
	const help = page.getByRole('button', { name: 'Aide : C/B moyen haut' });
	await expect(help).toBeFocused();
	const bubble = page.locator(`#${await help.getAttribute('aria-controls')}`);
	await expect(bubble).toBeVisible();
	// Story 3.12: the bubble holds the tooltip, the description of the "?", and the glossary link.
	await expect(bubble.getByRole('tooltip')).toHaveCount(1);
	await expect(help).toHaveAccessibleDescription(/C\/B/);
	await page.keyboard.press('Escape');
	await expect(bubble).toBeHidden();
	await expect(help).toBeFocused();
	// By the pointer: over the "?" of a column of the figures, it opens; elsewhere, it closes.
	// By a click, it stays open while the pointer leaves, and a click elsewhere closes it; the
	// page is checked with axe while it is open.
	await help.click();
	await expect(bubble).toBeVisible();
	await page.mouse.move(0, 0);
	await expect(bubble).toBeVisible();
	await expectSoundPage(page);
	await page.locator('h1').click();
	await expect(bubble).toBeHidden();
	const column = page.getByRole('button', { name: 'Aide : Ventes' });
	const columnBubble = page.locator(`#${await column.getAttribute('aria-controls')}`);
	await column.hover();
	await expect(columnBubble).toBeVisible();
	await page.mouse.move(0, 0);
	await expect(columnBubble).toBeHidden();
	// The column is named by its name alone, without its "?".
	await expect(page.getByRole('columnheader', { name: 'Ventes', exact: true })).toHaveCount(1);
	// Escape closes a bubble opened under the pointer and nothing else: the value being typed
	// stays; a second Escape then gives back the value before, as always.
	const field = page.locator('#j-judged_avg_high_pe');
	await field.fill('25');
	await column.hover();
	await expect(columnBubble).toBeVisible();
	await page.keyboard.press('Escape');
	await expect(columnBubble).toBeHidden();
	await expect(field).toHaveValue('25');
	await expect(field).toBeFocused();
	await page.keyboard.press('Escape');
	await expect(field).toHaveValue('');
	await page.mouse.move(0, 0);
	await expectSoundPage(page);
	await page.getByRole('button', { name: 'Terminer la modification' }).click();

	// E03-REQ-152 — one rhythm: the blocks of the study's column stand at one same gap.
	const gaps = await page.locator('[data-study-body] > div > *').evaluateAll((blocks) => {
		const shown = blocks.map((b) => b.getBoundingClientRect()).filter((r) => r.height > 0);
		return shown.slice(1).map((r, i) => Math.round(r.top - shown[i]!.bottom));
	});
	expect(gaps.length).toBeGreaterThan(3);
	expect(new Set(gaps)).toEqual(new Set([24]));

	// E03-REQ-155 — on a phone, the judgments and their references read without scrolling sideways.
	await page.setViewportSize({ width: 390, height: 844 });
	await expect(judgments).toBeVisible();
	await expect(reference('judged_avg_high_pe')).toBeVisible();
	const wide = await page.evaluate(() => document.documentElement.scrollWidth);
	expect(wide).toBeLessThanOrEqual(390);
	const target = (await page.getByRole('button', { name: 'Aide : C/B moyen haut' }).boundingBox())!;
	expect(target.width).toBeGreaterThanOrEqual(24);
	await expectSoundPage(page);
});
