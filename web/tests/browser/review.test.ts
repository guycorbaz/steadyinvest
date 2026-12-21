// A member reviews the new data line by line (epic 4, story 7). RVW.SW of the stand-in, constructed
// for this test as a copy of RSLT.SW, publishes 2021 to 2025; Anna studies it and types its
// judgments, then the test serves its statements with 2026 (`EODHD_ANSWERS`, a copy of
// `docker/eodhd-stand-in`) and a run brings that year. On a phone the lines are for reading; under
// the lock Anna applies each line with the keyboard, the verdict stays hatched "under review" and
// validation lists the review until each judgment is confirmed, and the history names each step,
// in both languages (E04-REQ-72, 74 to 79, 81, 83).
// The study of RVW.SW stays, as every study does: no later test reads it. The statements go back
// to once a week, RVW.SW leaves the watchlist, the stand-in serves its first statements again, the
// lock ends and Anna reads French after the test, whether it passed or not.
import { readFileSync, writeFileSync } from 'node:fs';
import { expect, test, type Page } from '@playwright/test';
import { expectSoundPage, failOnErrors, openAdministration, PASSWORD, signIn } from './page';

test.skip(
	!process.env.EODHD_ANSWERS,
	'EODHD_ANSWERS names the copy of docker/eodhd-stand-in that this test changes: run it with docker/test-image.sh'
);

const statementsFile = () => `${process.env.EODHD_ANSWERS}/fundamentals/RVW.SW`;
/** The statements of RVW.SW as the stand-in serves them before the test. */
let served = '';

/** The statements of RVW.SW with the year 2026 added, constructed as the earlier years. */
function publish2026() {
	const file = statementsFile();
	served = readFileSync(file, 'utf8');
	const company = JSON.parse(served);
	const end = '2026-12-31';
	const financials = company.Financials;
	financials.Income_Statement.yearly[end] = {
		date: end,
		currency_symbol: 'CHF',
		totalRevenue: '11800',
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

// Whatever happened, the later tests meet what they met before.
test.afterEach(async ({ browser }) => {
	if (served !== '') writeFileSync(statementsFile(), served);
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

test('a member applies the new data line by line and confirms each judgment', async ({ page }) => {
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
		['Bénéfice par action estimé haut', '15'],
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

	// E04-REQ-72 — on a phone, the lines are for reading, even under the lock.
	await page.setViewportSize({ width: 390, height: 900 });
	await review.click();
	await expect(band.getByRole('row', { name: /^Ventes 2026/ })).toBeVisible();
	await expect(band.getByRole('button', { name: /^Appliquer/ })).toHaveCount(0);
	await review.click();
	await page.setViewportSize({ width: 1280, height: 900 });

	await page.getByRole('button', { name: 'Modifier', exact: true }).click();
	await expect(page.getByRole('button', { name: 'Terminer la modification' })).toBeVisible();
	await review.click();
	const lines = band.locator('[data-line]');
	const count = await lines.count();
	expect(count).toBeGreaterThan(3);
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
	await expect(awaiting).toHaveCount(5);
	await expect(
		page.getByRole('button', { name: 'Confirmer : C/B moyen haut' })
	).toBeVisible();
	await expect(page.getByRole('button', { name: 'Modifier : C/B moyen haut' })).toBeVisible();
	await expectSoundPage(page);
	// "Modifier" leads to the field of the judgment.
	await page.getByRole('button', { name: 'Modifier : C/B moyen bas' }).click();
	await expect(page.getByLabel('C/B moyen bas', { exact: true })).toBeFocused();
	// E04-REQ-78 — each judgment confirmed; the verdict switches at the last.
	while ((await awaiting.count()) > 0) {
		await saving(page, () =>
			page.getByRole('button', { name: /^Confirmer : / }).first().click()
		);
	}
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
