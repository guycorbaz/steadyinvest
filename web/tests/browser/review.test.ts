// A member reviews the new data line by line (epic 4, story 7). RVW.SW of the stand-in, constructed
// for this test as a copy of RSLT.SW, publishes 2021 to 2025; Anna studies it and types its
// judgments, then the test serves its statements with 2026 (`EODHD_ANSWERS`, a copy of
// `docker/eodhd-stand-in`) and a run brings that year. Iris (read-only, created by
// `shared.test.ts`) reads the lines without a button. On a phone the lines and the marks are for
// reading, even under the lock; on a wide screen Anna declines a line and takes it back with
// Undo, applies each line with the keyboard, the verdict stays on the earlier figures, hatched
// "under review", and validation lists the review until each judgment is confirmed; the focus
// never falls to the page, and the history names each step, in both languages (E04-REQ-72 to 79,
// 81, 83).
// Before that, a run from another tab makes a line wait no more (`not_waiting`), and a split
// listed after the first feed disables Apply, with the reason, until Anna rejects it; Decline stays open.
// The study of RVW.SW stays, as every study does: no later test reads it. The statements go back
// to once a week, RVW.SW leaves the watchlist, the stand-in serves its first statements and an
// empty split feed again, Iris's browser closes, the lock ends and Anna reads French after the
// test, whether it passed or not.
import { readFileSync, writeFileSync } from 'node:fs';
import { expect, test, type BrowserContext, type Page } from '@playwright/test';
import { expectSoundPage, failOnErrors, openAdministration, PASSWORD, signIn } from './page';

test.skip(
	!process.env.EODHD_ANSWERS,
	'EODHD_ANSWERS names the copy of docker/eodhd-stand-in that this test changes: run it with docker/test-image.sh'
);

const statementsFile = () => `${process.env.EODHD_ANSWERS}/fundamentals/RVW.SW`;
/** The statements of RVW.SW as the stand-in serves them before the test. */
let served = '';

/** The statements of RVW.SW with the year 2026 added, constructed as the earlier years, and its
 * sales as given. */
function publish2026(sales = '11800') {
	const file = statementsFile();
	if (served === '') served = readFileSync(file, 'utf8');
	const company = JSON.parse(served);
	const end = '2026-12-31';
	const financials = company.Financials;
	financials.Income_Statement.yearly[end] = {
		date: end,
		currency_symbol: 'CHF',
		totalRevenue: sales,
		incomeBeforeTax: '1410',
		netIncome: '1050'
	};
	financials.Balance_Sheet.yearly[end] = {
		date: end,
		currency_symbol: 'CHF',
		totalStockholderEquity: '4500',
		commonStockSharesOutstanding: '100'
	};
	financials.Cash_Flow.yearly[end] = { date: end, dividendsPaid: '-420' };
	writeFileSync(file, JSON.stringify(company, null, 1));
}

async function statementsAtEveryUpdate(page: Page, daily: boolean) {
	await openAdministration(page, 'Fournisseur de données');
	await page
		.getByLabel('Lire les comptes')
		.selectOption(daily ? 'À chaque mise à jour' : 'Une fois par semaine');
	await page.getByRole('button', { name: 'Enregistrer la fréquence' }).click();
	await expect(page.getByText(/^La fréquence est enregistrée\./)).toBeVisible();
}

/** Do something that sends one change, and wait until the server answered and the page says so. */
async function saving(page: Page, action: () => Promise<void>) {
	const answered = page.waitForResponse((r) => /\/entries$/.test(r.url()));
	await action();
	expect((await answered).status()).toBe(200);
	await expect(page.getByText(/^Enregistré à \d\d:\d\d$/)).toBeVisible();
}

let study = '';
/** The browser of Iris, closed after the test whatever happened. */
let irisContext: BrowserContext | null = null;
/** The split feed of RVW.SW that the next request of the server reads. */
const serveSplits = (entries: { date: string; split: string }[]) =>
	writeFileSync(`${process.env.EODHD_ANSWERS}/splits/RVW.SW`, JSON.stringify(entries));

/** A run of RVW.SW from another tab of the same member, to its end. */
async function updateElsewhere(page: Page) {
	const other = await page.context().newPage();
	failOnErrors(other);
	await other.goto('/watchlist');
	await other.getByRole('button', { name: 'Mettre à jour RVW.SW' }).click();
	await expect(other.getByText('RVW.SW est mis à jour.')).toBeVisible({ timeout: 60_000 });
	await other.close();
}

// Whatever happened, the later tests meet what they met before.
test.afterEach(async ({ browser }) => {
	await irisContext?.close();
	irisContext = null;
	if (served !== '') writeFileSync(statementsFile(), served);
	served = '';
	if (process.env.EODHD_ANSWERS) serveSplits([]);
	const page = await browser.newPage();
	await page.goto('/');
	await signIn(page, 'Anna', PASSWORD);
	await page.getByLabel(/^(Langue|Language)$/).selectOption('fr');
	await expect(page.getByLabel('Langue')).toBeVisible();
	await statementsAtEveryUpdate(page, false);
	await page.getByRole('navigation').getByRole('link', { name: 'Liste de suivi' }).click();
	const remove = page.getByRole('button', { name: 'Retirer RVW.SW de la liste de suivi' });
	await page.waitForLoadState('networkidle');
	if ((await remove.count()) > 0) {
		await remove.click();
		await expect(page.getByText(/^RVW\.SW n'est plus dans la liste de suivi/)).toBeVisible();
	}
	if (study !== '') {
		// A lock left by a failed test ends; "Terminer la modification" shows only to its holder.
		await page.goto(study);
		await page.waitForLoadState('networkidle');
		const finish = page.getByRole('button', { name: 'Terminer la modification' });
		const edit = page.getByRole('button', { name: 'Modifier', exact: true });
		if ((await edit.count()) > 0) {
			await edit.click();
			await finish.click();
		}
	}
	await page.close();
});

test('a member applies the new data line by line and confirms each judgment', async ({
	page,
	browser
}) => {
	// Two fetches, a run and some forty entries; the cleanup after the test shares this time.
	test.setTimeout(480_000);
	failOnErrors(page);
	await page.goto('/');
	await signIn(page, 'Anna', PASSWORD);
	await page.getByLabel(/^(Langue|Language)$/).selectOption('fr');
	const menu = page.getByRole('navigation');
	await statementsAtEveryUpdate(page, true);

	await menu.getByRole('link', { name: 'Liste de suivi' }).click();
	await page.getByLabel('Symbole avec le suffixe de sa bourse').fill('RVW.SW');
	await page.getByRole('button', { name: 'Chercher la société' }).click();
	await page
		.getByRole('button', { name: 'Ajouter à la liste de suivi' })
		.click({ timeout: 30_000 });
	await expect(page.getByRole('rowheader', { name: /RVW\.SW/ })).toBeVisible();
	await menu.getByRole('link', { name: 'Études' }).click();
	await page.getByRole('link', { name: 'Nouvelle étude' }).click();
	const fromFetch = page.getByRole('region', { name: "À partir des données d'EODHD" });
	await fromFetch.getByLabel('Symbole avec le suffixe de sa bourse').fill('RVW.SW');
	await fromFetch.getByRole('button', { name: 'Chercher la société' }).click();
	await fromFetch.getByRole('button', { name: "Créer l'étude" }).click({ timeout: 30_000 });
	await expect(page.getByRole('heading', { level: 1 })).toHaveText('Example Review SA');
	study = page.url();

	// The judgments that the verdict uses, typed before the new year arrives.
	await page.getByRole('button', { name: 'Modifier', exact: true }).click();
	for (const [label, value] of [
		['C/B moyen haut', '20'],
		['C/B moyen bas', '10'],
		// No high estimate: the verdict then follows the latest EPS, which 2026 changes.
		['Croissance estimée du bénéfice par action, % par an', '5'],
		['Bénéfice par action estimé bas', '8']
	]) {
		await page.getByLabel(label!, { exact: true }).fill(value!);
		await saving(page, () => page.keyboard.press('Tab'));
	}
	await page.getByRole('button', { name: 'Terminer la modification' }).click();

	// A run of RVW.SW brings 2026.
	publish2026();
	await menu.getByRole('link', { name: 'Liste de suivi' }).click();
	await page.getByRole('button', { name: 'Mettre à jour RVW.SW' }).click();
	await expect(
		page.locator('[data-new-data]').filter({ visible: true })
	).toHaveText('Nouvelles données en attente', { timeout: 30_000 });
	await page.goto(study);
	const band = page.locator('[data-new-data-band]');
	const review = band.getByRole('button', { name: 'Examiner' });
	// The verdict before the review: the ratio of the figures in use.
	const ratio = page.locator('#study-verdict').getByText(/^Hausse\/baisse /);
	const before = await ratio.textContent();

	// E04-REQ-72 — a read-only member reads the lines, without a button.
	irisContext = await browser.newContext();
	const iris = await irisContext.newPage();
	failOnErrors(iris);
	await iris.goto('/');
	await signIn(iris, 'Iris', PASSWORD);
	await expect(iris.getByRole('navigation')).toBeVisible();
	await iris.goto(study);
	const irisBand = iris.locator('[data-new-data-band]');
	await irisBand.getByRole('button', { name: /^(Review|Examiner)$/ }).click();
	await expect(irisBand.locator('[data-line]').first()).toBeVisible();
	await expect(irisBand.locator('[data-apply]')).toHaveCount(0);

	// E04-REQ-72 — on a phone, the lines are for reading, even under the lock.
	await page.getByRole('button', { name: 'Modifier', exact: true }).click();
	await expect(page.getByRole('button', { name: 'Terminer la modification' })).toBeVisible();
	await page.setViewportSize({ width: 390, height: 900 });
	await review.click();
	await expect(band.getByRole('row', { name: /^Ventes 2026/ })).toBeVisible();
	await expect(band.getByRole('button', { name: /^(Appliquer|Écarter)/ })).toHaveCount(0);
	await page.setViewportSize({ width: 1280, height: 900 });

	// A value that no longer waits (`not_waiting`): a run from another tab brings other sales for
	// 2026 while this page shows the earlier ones. The page reads the study again and the focus
	// goes to the first line, never to the page.
	publish2026('11900');
	await updateElsewhere(page);
	await band.getByRole('button', { name: 'Appliquer Ventes 2026' }).click();
	await expect(page.getByText(/^Non enregistré — Cette valeur n'attend plus/)).toBeVisible();
	await expect(band.locator('[data-apply]').first()).toBeFocused();

	// While a split waits, Apply stays in the tab order, disabled, with the reason beside it;
	// Decline, which brings nothing in, stays open (review of #335); once the split is rejected,
	// Apply applies again. The split, constructed, is listed after the first feed, so it waits.
	serveSplits([{ date: '2025-06-02', split: '2.000000/1.000000' }]);
	await updateElsewhere(page);
	const suspended = band.locator('[data-suspended]');
	const reason = /^Un split de ce titre attend une décision\./;
	await expect(suspended).toHaveText(reason, { timeout: 15_000 });
	const applying = band.getByRole('button', { name: /^Appliquer / }).first();
	await expect(applying).toHaveAttribute('aria-disabled', 'true');
	await expect(applying).toHaveAttribute('aria-describedby', 'new-data-suspended');
	await expect(applying).toHaveAccessibleDescription(reason);
	await expect(band.getByRole('button', { name: /^Écarter / }).first()).not.toHaveAttribute(
		'aria-disabled'
	);
	await page
		.getByRole('button', { name: /^Rejeter le split 2:1 du 02\.06\.2025, RVW\.SW/ })
		.click();
	await page.getByRole('dialog').getByRole('button', { name: 'Rejeter' }).click();
	await expect(suspended).toHaveCount(0);
	await expect(band.locator('[data-apply]').first()).toHaveAttribute('aria-disabled', 'false');

	const lines = band.locator('[data-line]');
	const count = await lines.count();
	expect(count).toBeGreaterThan(3);
	// E04-REQ-75 — a line declined leaves the list; Undo brings it back.
	const first = await lines.first().getAttribute('data-line');
	await saving(page, () => band.getByRole('button', { name: /^Écarter / }).first().click());
	await expect(lines).toHaveCount(count - 1);
	await expect(band.locator(`[data-line="${first}"]`)).toHaveCount(0);
	await expect(band.locator('[data-apply]').first()).toBeFocused();
	await expect(page.locator('#validation-blockers')).toContainText('Examen des nouvelles données');
	const undone = page.waitForResponse((r) => /\/undo$/.test(r.url()));
	await page.getByRole('button', { name: 'Annuler la saisie' }).click();
	expect((await undone).status()).toBe(200);
	await expect(lines).toHaveCount(count);
	await expect(page.locator('#validation-blockers')).not.toContainText(
		'Examen des nouvelles données'
	);
	// No mark on a judgment while a line waits.
	await expect(page.locator('[data-review]')).toHaveCount(0);
	// E04-REQ-74 — Ventes 2026 applied with the keyboard; the focus goes to the next line.
	const apply = band.getByRole('button', { name: 'Appliquer Ventes 2026' });
	await apply.focus();
	await saving(page, () => page.keyboard.press('Enter'));
	await expect(lines).toHaveCount(count - 1);
	await expect(band.locator('[data-apply]').first()).toBeFocused();
	// E04-REQ-77, 81 — the verdict stays on the earlier facts, hatched, and validation waits.
	await expect(page.getByText(/nouvelles données en cours d'examen/).first()).toBeVisible();
	await expect(page.locator('#validation-blockers')).toContainText('Examen des nouvelles données');
	await expectSoundPage(page);
	// Every other line, applied.
	while ((await lines.count()) > 0) {
		await saving(page, () => band.locator('[data-apply]').first().click());
	}
	// E04-REQ-76 — no line waits: the band asks for the judgments, and takes the focus.
	const reviewBand = page.locator('[data-review-band]');
	await expect(reviewBand).toBeFocused();
	await expect(reviewBand).toContainText("Nouvelles données en cours d'examen");
	const awaiting = page.locator('[data-review="awaits"]');
	await expect(awaiting).toHaveCount(6);
	await expect(ratio).toHaveText(before!);
	await expect(
		page.getByRole('button', { name: 'Confirmer : C/B moyen haut' })
	).toBeVisible();
	await expect(page.getByRole('button', { name: 'Modifier : C/B moyen haut' })).toBeVisible();
	await expectSoundPage(page);
	// On a phone, the marks are for reading: no "Confirmer", no "Modifier : …".
	await page.setViewportSize({ width: 390, height: 900 });
	await expect(page.locator('[data-review]').first()).toBeVisible();
	await expect(page.getByRole('button', { name: /^Confirmer : / })).toHaveCount(0);
	await expect(page.getByRole('button', { name: /^Modifier : / })).toHaveCount(0);
	await page.setViewportSize({ width: 1280, height: 900 });
	// The item of "Before validating" leads to the first "Confirmer".
	await page
		.locator('#validation-blockers')
		.getByRole('button', { name: 'Examen des nouvelles données' })
		.click();
	await expect(page.locator('[data-review="awaits"] [data-confirm]').first()).toBeFocused();
	// "Modifier" leads to the field of the judgment.
	await page.getByRole('button', { name: 'Modifier : C/B moyen bas' }).click();
	await expect(page.getByLabel('C/B moyen bas', { exact: true })).toBeFocused();
	// E04-REQ-78 — each judgment confirmed with the keyboard; the focus goes to the next one, and
	// after the last to the verdict, which switches then.
	while ((await awaiting.count()) > 1) {
		await page.getByRole('button', { name: /^Confirmer : / }).first().focus();
		await saving(page, () => page.keyboard.press('Enter'));
		await expect(page.locator('[data-review="awaits"] [data-confirm]').first()).toBeFocused();
		await expect(ratio).toHaveText(before!);
	}
	await page.getByRole('button', { name: /^Confirmer : / }).first().focus();
	await saving(page, () => page.keyboard.press('Enter'));
	await expect(page.locator('#study-verdict')).toBeFocused();
	await expect(ratio).not.toHaveText(before!);
	await expect(reviewBand).toHaveCount(0);
	await expect(page.getByText(/nouvelles données en cours d'examen/)).toHaveCount(0);
	await expect(page.locator('#validation-blockers')).not.toContainText(
		'Examen des nouvelles données'
	);
	await page.getByRole('button', { name: 'Terminer la modification' }).click();

	// E04-REQ-83 — the history names each step and its author.
	await page.getByRole('button', { name: 'Historique', exact: true }).click();
	const history = page.getByRole('table', { name: 'Historique' });
	await expect(history.getByRole('row', { name: /Valeur appliquée : Ventes 2026/ })).toContainText(
		'Anna'
	);
	await expect(
		history.getByRole('row', { name: /Jugement confirmé : C\/B moyen haut/ })
	).toContainText('Anna');
	await page.getByLabel('Langue').selectOption('en');
	const english = page.getByRole('table', { name: 'History' });
	await expect(english.getByRole('row', { name: /Value applied: Sales 2026/ })).toBeVisible();
	await expect(
		english.getByRole('row', { name: /Judgment confirmed: Average high P\/E/ })
	).toBeVisible();
	await page.getByLabel('Language').selectOption('fr');
});
