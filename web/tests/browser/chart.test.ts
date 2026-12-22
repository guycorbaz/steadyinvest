// Anna moves the judgment lines of the study that `verdict.test.ts` filled and checked: five years,
// the EPS growth accepted, high and low P/E 20 and 10, the price 100, every figure ✓, the sales
// growth still only proposed. She drags the high P/E line fast with the mouse, drags the sales
// growth line, moves the EPS growth line with the arrow keys and types a low P/E; the field and the
// line agree, at most one request is open at a time, and the verdict is said once the line is
// released. Her number format is `1 234,56`. With STEADYINVEST_SCREENS set, the study page is
// photographed there, full and provisional, for a review of the screens.
import { expect, test, type Page } from '@playwright/test';
import { expectSoundPage, failOnErrors, PASSWORD, signIn } from './page';

const SCREENS = process.env.STEADYINVEST_SCREENS;

/** Wait until the entry sent by `action` is stored and the page says so. */
async function saving(page: Page, action: () => Promise<void>) {
	const answered = page.waitForResponse((r) => /\/entries$/.test(r.url()));
	await action();
	expect((await answered).status()).toBe(200);
	await expect(page.getByText(/^Enregistré à \d\d:\d\d$/)).toBeVisible();
}

/** The value of a field as the page shows a stored figure: `1 234,5`. */
const typed = (value: string) => value.replace('.', ',');

const LINES = {
	highPe: 'C/B moyen haut, ligne',
	lowPe: 'C/B moyen bas, ligne',
	sales: 'Croissance estimée des ventes, % par an, ligne',
	eps: 'Croissance estimée du bénéfice par action, % par an, ligne'
} as const;

async function open(page: Page, name: string) {
	await page.getByRole('navigation').getByRole('link', { name: 'Études' }).click();
	await page.getByRole('link', { name }).click();
	await expect(page.getByRole('heading', { level: 1 })).toHaveText(name);
}

/** Drag the knob of a line by `dy` pixels, in many small moves, without releasing it. */
async function grab(page: Page, line: string, dy: number) {
	const knob = page.getByRole('slider', { name: line }).locator('circle.knob');
	// In the middle of the window: never under the verdict bar that stays at the top.
	await knob.evaluate((el) => el.scrollIntoView({ block: 'center' }));
	const box = (await knob.boundingBox())!;
	const x = box.x + box.width / 2;
	const y = box.y + box.height / 2;
	await page.mouse.move(x, y);
	await page.mouse.down();
	await page.mouse.move(x, y + dy, { steps: 20 });
}

test('the judgment lines are dragged, moved with the keys and typed, and the chart has its table', async ({
	page
}) => {
	test.setTimeout(120_000);
	failOnErrors(page);
	await page.setViewportSize({ width: 1280, height: 900 });
	await page.goto('/');
	await signIn(page, 'Anna', PASSWORD);
	await open(page, 'Example Hand AG');

	// E03-REQ-83, 89 — the semi-log chart and the table of its values.
	const growth = page.getByRole('figure', {
		name: 'Ventes, bénéfice par action et cours sur une échelle semi-logarithmique'
	});
	await expect(growth.locator('svg')).toBeVisible();
	const table = growth.getByRole('table', { name: /^Valeurs du graphique/ });
	await expect(table.getByRole('row')).toHaveCount(1 + 5 + 2);
	// Story 3.11 (E03-REQ-144) — the chart gives sales in millions: 146 typed is 0,000146.
	await expect(table.getByRole('row', { name: /^2024 / })).toContainText('0,000146');
	await expect(table.getByRole('row', { name: /^2024 / })).toContainText('3,00');
	// E03-REQ-139 — every figure of this study is typed by hand: another point, said in the table.
	await expect(table.getByRole('row', { name: /^2024 / })).toContainText('3,00(Saisi à la main)');
	await expect(growth.locator('[data-typed-point]')).toHaveCount(5 * 4);
	await expect(growth.locator('[data-typed-legend]')).toContainText('□ ○ ▯ creux : saisi à la main');
	// E03-REQ-84 — the sales growth is not judged: its projection is proposed, dotted.
	await expect(table).toContainText(
		/Ventes, millions, proposé : 0,000\d+ en 2024, 0,000\d+ en 2029, \d+,\d % par an/
	);
	// Story 3.11 (E03-REQ-151) — no series is named inside the plot: the legend says what is dotted.
	await expect(growth.locator('[data-chart-legend]')).toContainText('┅ Proposé');
	await expect(growth.locator('path[stroke-dasharray="2 4"]')).toHaveCount(1);
	const pe = page.getByRole('figure', { name: 'C/B haut et bas par année' });
	await expect(pe.getByRole('table')).toContainText('C/B moyen haut : 20');
	// E01-REQ-23, 26 — the starting point of the projections: nobody chose, so the trailing twelve
	// months; none is kept for a study typed by hand, so the latest fiscal year, and why.
	const start = page.locator('[data-judgment="projection_start"]');
	await expect(start).toContainText('Douze derniers mois');
	await expect(start.locator('[data-start="eps"]')).toHaveText(
		/^Départ de la projection du bénéfice : Exercice 2024 : 3(,0+)? \(pas de douze derniers mois\)$/
	);
	await expect(start.locator('[data-start="sales"]')).toContainText(
		'(pas de douze derniers mois pour les ventes)'
	);
	// Read without the lock: the lines are drawn, none can be moved.
	await expect(page.getByRole('slider')).toHaveCount(0);
	await expectSoundPage(page);
	if (SCREENS) await page.screenshot({ path: `${SCREENS}/study-full.png`, fullPage: true });

	await page.getByRole('button', { name: 'Modifier' }).click();
	await expect(page.getByRole('slider')).toHaveCount(4);
	await expect(page.getByLabel('Point de départ des projections')).toHaveValue(
		'trailing_twelve_months'
	);
	await expectSoundPage(page);

	// E03-REQ-85, 87, 90 — the high P/E line dragged fast: previews one at a time, the last value
	// last; the field follows the line; the verdict is said once, after the release.
	let open_ = 0;
	let most = 0;
	let previews = 0;
	await page.route('**/preview', async (route) => {
		open_ += 1;
		previews += 1;
		most = Math.max(most, open_);
		await new Promise((r) => setTimeout(r, 150));
		await route.continue();
		open_ -= 1;
	});
	const announced = page.locator('#verdict-announced');
	const said = await announced.textContent();
	// Every text the live region takes, from here on: one announcement per release.
	await announced.evaluate((el) => {
		const w = window as unknown as { heard: string[] };
		w.heard = [];
		new MutationObserver(() => {
			const text = el.textContent ?? '';
			if (w.heard.at(-1) !== text) w.heard.push(text);
		}).observe(el, { childList: true, characterData: true, subtree: true });
	});
	const heard = () => page.evaluate(() => (window as unknown as { heard: string[] }).heard);
	const highPe = page.getByRole('slider', { name: LINES.highPe });
	const highField = page.getByLabel(LINES.highPe, { exact: true }).and(page.getByRole('textbox'));
	await grab(page, LINES.highPe, -70);
	const shown = (await highPe.getAttribute('aria-valuenow'))!;
	expect(Number(shown)).toBeGreaterThan(20);
	await expect(highField).toHaveValue(typed(shown));
	await expect(announced).toHaveText(said ?? '');
	expect(await heard()).toEqual([]);
	await saving(page, () => page.mouse.up());
	expect(previews).toBeGreaterThan(0);
	expect(most).toBe(1);
	await expect(highField).toHaveValue(typed(shown));
	await expect(page.getByLabel('C/B moyen haut', { exact: true })).toHaveValue(typed(shown));
	await expect(highPe).toHaveAttribute('aria-valuenow', shown);
	await expect(announced).not.toHaveText(said ?? '');
	await expect(announced).toContainText('Hausse/baisse');
	await page.waitForTimeout(1000);
	expect(await heard()).toHaveLength(1);

	// E03-REQ-86 — the sales growth dragged: Anna's judgment in place of the proposal.
	await grab(page, LINES.sales, -30);
	const sales = (await page.getByRole('slider', { name: LINES.sales }).getAttribute('aria-valuenow'))!;
	await saving(page, () => page.mouse.up());
	await expect(
		page.getByLabel('Croissance estimée des ventes, % par an', { exact: true })
	).toHaveValue(typed(sales));
	await expect(growth.locator('path[stroke-dasharray="2 4"]')).toHaveCount(0);
	await page
		.getByRole('button', { name: 'Détails de Croissance estimée des ventes, % par an' })
		.click();
	await expect(
		page
			.getByRole('region', { name: 'Détails de Croissance estimée des ventes, % par an' })
			.getByText('Anna', { exact: true })
	).toBeVisible();

	// E03-REQ-88 — a focused line moves one step for each arrow key, stored once the keys rest.
	const eps = page.getByRole('slider', { name: LINES.eps });
	const before = Number(await eps.getAttribute('aria-valuenow'));
	await eps.focus();
	await saving(page, async () => {
		for (let i = 0; i < 3; i += 1) await page.keyboard.press('ArrowUp');
	});
	const after = (before + 0.3).toFixed(1);
	await expect(eps).toHaveAttribute('aria-valuenow', String(Number(after)));
	await expect(
		page.getByLabel('Croissance estimée du bénéfice par action, % par an', { exact: true })
	).toHaveValue(typed(String(Number(after))));

	// E03-REQ-85 — a typed value moves the line.
	const lowField = page.getByLabel(LINES.lowPe, { exact: true }).and(page.getByRole('textbox'));
	await lowField.fill('9,5');
	await saving(page, () => page.keyboard.press('Enter'));
	await expect(page.getByRole('slider', { name: LINES.lowPe })).toHaveAttribute(
		'aria-valuenow',
		'9.5'
	);

	// Story 4 — moving a line is input: past 30 seconds, it sends the activity signal.
	await page.waitForTimeout(31_000);
	const signalled = page.waitForRequest((r) => /\/lock\/activity$/.test(r.url()));
	await page.getByRole('slider', { name: LINES.lowPe }).focus();
	await saving(page, async () => {
		await page.keyboard.press('ArrowDown');
		await signalled;
	});
	await expect(page.getByRole('slider', { name: LINES.lowPe })).toHaveAttribute(
		'aria-valuenow',
		'9.4'
	);
	await expectSoundPage(page);

	// AD-6, INV-1 — a line not set, pressed and released with a jitter below one step, stores nothing.
	const lowField2 = page.getByLabel(LINES.lowPe, { exact: true }).and(page.getByRole('textbox'));
	await lowField2.fill('');
	await saving(page, () => page.keyboard.press('Enter'));
	const unset = page.getByRole('slider', { name: LINES.lowPe });
	await expect(unset).toHaveAttribute('aria-valuetext', /^non fixé, depuis /);
	let entries = 0;
	page.on('request', (r) => {
		if (/\/entries$/.test(r.url())) entries += 1;
	});
	await grab(page, LINES.lowPe, 0.2);
	await page.mouse.up();
	await page.waitForTimeout(1500);
	expect(entries).toBe(0);
	await expect(unset).toHaveAttribute('aria-valuetext', /^non fixé, depuis /);

	// Screens, section 3 — no line dragging on a narrow screen; the charts and their fields are
	// hidden (E03-REQ-116); the judgment is read among the judgments, without its field.
	await page.setViewportSize({ width: 500, height: 900 });
	await expect(page.getByRole('slider')).toHaveCount(0);
	await expect(lowField2).toBeHidden();
	await expect(page.getByLabel('C/B moyen bas', { exact: true })).toBeHidden();
	await expect(page.locator('[data-judgment="judged_avg_low_pe"]')).toBeVisible();
	await page.setViewportSize({ width: 1280, height: 900 });
	await expect(page.getByRole('slider')).toHaveCount(4);

	await page.getByRole('button', { name: 'Terminer la modification' }).click();
	await expect(page.getByRole('slider')).toHaveCount(0);

	if (SCREENS) {
		// A study with figures not checked yet: its verdict is provisional.
		await open(page, 'Example Foods SA');
		await page.screenshot({ path: `${SCREENS}/study-provisional.png`, fullPage: true });
	}
});
