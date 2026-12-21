// New results wait beside a study (epic 4, story 6). RSLT.SW of the stand-in, constructed for this
// test, publishes 2021 to 2025; the test then serves its statements with 2026 (`EODHD_ANSWERS`, a
// copy of `docker/eodhd-stand-in`). With the statements at every update, a run of RSLT.SW brings
// 2026: the draft study keeps its values and says that 2026 results are available, "Review" lists
// them, and the studies and the watchlist mark it, in both languages (E04-REQ-62, 67, 68, 71).
// The statements go back to once a week and RSLT.SW leaves the watchlist at the end.
import { readFileSync, writeFileSync } from 'node:fs';
import { expect, test, type Page } from '@playwright/test';
import { expectSoundPage, failOnErrors, openAdministration, PASSWORD, signIn } from './page';

test.skip(
	!process.env.EODHD_ANSWERS,
	'EODHD_ANSWERS names the copy of docker/eodhd-stand-in that this test changes: run it with docker/test-image.sh'
);

/** The statements of RSLT.SW with the year 2026 added, constructed as the earlier years. */
function publish2026() {
	const file = `${process.env.EODHD_ANSWERS}/fundamentals/RSLT.SW`;
	const company = JSON.parse(readFileSync(file, 'utf8'));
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

/** Once a week, or at every update. */
async function statementsAtEveryUpdate(page: Page, daily: boolean) {
	await openAdministration(page, 'Fournisseur de données');
	await page
		.getByLabel('Lire les comptes')
		.selectOption(daily ? 'À chaque mise à jour' : 'Une fois par semaine');
	await page.getByRole('button', { name: 'Enregistrer la fréquence' }).click();
	await expect(page.getByText(/^La fréquence est enregistrée\./)).toBeVisible();
}

/** The marks that the page shows: a list holds one form for phones and one for wider screens. */
const marks = (page: Page) => page.locator('[data-new-data]').filter({ visible: true });

test('new results wait beside a study and change nothing', async ({ page }) => {
	// Two fetches of three requests and a run of four, one second apart.
	test.setTimeout(180_000);
	failOnErrors(page);
	await page.goto('/');
	await signIn(page, 'Anna', PASSWORD);
	const menu = page.getByRole('navigation');
	// Anna reads French since the earlier tests.
	await statementsAtEveryUpdate(page, true);

	await menu.getByRole('link', { name: 'Liste de suivi' }).click();
	await page.getByLabel('Symbole avec le suffixe de sa bourse').fill('RSLT.SW');
	await page.getByRole('button', { name: 'Chercher la société' }).click();
	await page
		.getByRole('button', { name: 'Ajouter à la liste de suivi' })
		.click({ timeout: 30_000 });
	await expect(page.getByRole('rowheader', { name: /RSLT\.SW/ })).toBeVisible();
	await menu.getByRole('link', { name: 'Études' }).click();
	await page.getByRole('link', { name: 'Nouvelle étude' }).click();
	const fromFetch = page.getByRole('region', { name: "À partir des données d'EODHD" });
	await fromFetch.getByLabel('Symbole avec le suffixe de sa bourse').fill('RSLT.SW');
	await fromFetch.getByRole('button', { name: 'Chercher la société' }).click();
	await fromFetch.getByRole('button', { name: "Créer l'étude" }).click({ timeout: 30_000 });
	await expect(page.getByRole('heading', { level: 1 })).toHaveText('Example Results SA');
	const study = page.url();
	const band = page.locator('[data-new-data-band]');
	/** A sales cell of the study, by its year. */
	const salesOf = (year: number) => page.getByRole('button', { name: new RegExp(`\\(Ventes ${year}, `) });
	await expect(salesOf(2025)).toBeVisible();
	await expect(band).toHaveCount(0);

	// A run of RSLT.SW brings 2026.
	publish2026();
	await menu.getByRole('link', { name: 'Liste de suivi' }).click();
	await page.getByRole('button', { name: 'Mettre à jour RSLT.SW' }).click();
	await expect(marks(page)).toHaveText('Nouvelles données en attente', { timeout: 30_000 });
	await expectSoundPage(page);

	await page.goto(study);
	await expect(band.getByText('Les résultats 2026 sont disponibles.')).toBeVisible();
	await expect(band).toContainText('Vos jugements sont inchangés.');
	// The study keeps its figures until a member applies the new ones.
	await expect(salesOf(2025)).toBeVisible();
	await expect(salesOf(2026)).toHaveCount(0);
	const review = band.getByRole('button', { name: 'Examiner' });
	await expect(review).toHaveAttribute('aria-expanded', 'false');
	await review.click();
	await expect(review).toHaveAttribute('aria-expanded', 'true');
	const sales = band.getByRole('row', { name: /^Ventes 2026/ });
	await expect(sales.getByRole('cell')).toHaveText(['—', /^11\s800 CHF$/]);
	await expectSoundPage(page);

	await menu.getByRole('link', { name: 'Études' }).click();
	const line = page.getByRole('row').filter({ hasText: 'RSLT.SW' });
	await expect(line.locator('[data-new-data]')).toHaveText('Nouvelles données en attente');

	await page.getByLabel('Langue').selectOption('en');
	await expect(line.locator('[data-new-data]')).toHaveText('New data waiting');
	await page.goto(study);
	await expect(band.getByText('2026 results are available.')).toBeVisible();
	await expect(band).toContainText('Your judgments are unchanged.');
	await band.getByRole('button', { name: 'Review' }).click();
	await expect(band.getByRole('columnheader', { name: 'Waiting' })).toBeVisible();
	await page.getByLabel('Language').selectOption('fr');

	// Once a week again, and out of the watchlist.
	await statementsAtEveryUpdate(page, false);
	await menu.getByRole('link', { name: 'Liste de suivi' }).click();
	await page.getByRole('button', { name: 'Retirer RSLT.SW de la liste de suivi' }).click();
	await expect(page.getByText(/^RSLT\.SW n'est plus dans la liste de suivi/)).toBeVisible();
});
