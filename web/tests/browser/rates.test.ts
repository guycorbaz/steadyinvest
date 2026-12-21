// The rates to CHF of the currencies in use (epic 4, story 5). FXCO.AS of the stand-in is quoted in
// EUR and reports in USD; the stand-in serves EURCHF.FOREX and USDCHF.FOREX, constructed in the
// shape of EODHD's `/eod`, dated two days and one day before today by `docker/test-image.sh`. Anna
// updates FXCO.AS: "Data provider" lists EUR and USD with the latest rate and its session, the
// log names the sessions that the run brought, in both languages (E04-REQ-54, 60). FXCO.AS leaves
// the watchlist at the end: no later test meets its currencies.
import { readFileSync } from 'node:fs';
import { expect, test } from '@playwright/test';
import { expectSoundPage, failOnErrors, openAdministration, PASSWORD, signIn } from './page';

test.skip(
	!process.env.EODHD_ANSWERS,
	'EODHD_ANSWERS names the copy of docker/eodhd-stand-in with its dates: run it with docker/test-image.sh'
);

/** The first and the last session of an answer of the stand-in, as the page writes a day. */
function sessions(answer: string): [string, string] {
	const bars = JSON.parse(readFileSync(`${process.env.EODHD_ANSWERS}/${answer}`, 'utf8'));
	const day = (date: string) => date.split('-').reverse().join('.');
	return [day(bars.at(0).date), day(bars.at(-1).date)];
}

test('the rates of the currencies in use arrive with an update', async ({ page }) => {
	// A fetch of three requests, then a run of four, five seconds apart.
	test.setTimeout(180_000);
	failOnErrors(page);
	await page.goto('/');
	await signIn(page, 'Anna', PASSWORD);
	const menu = page.getByRole('navigation');
	// Anna reads French and writes numbers as 1 234,56 since the earlier tests.
	await menu.getByRole('link', { name: 'Liste de suivi' }).click();
	await page.getByLabel('Symbole avec le suffixe de sa bourse').fill('FXCO.AS');
	await page.getByRole('button', { name: 'Chercher la société' }).click();
	await page
		.getByRole('button', { name: 'Ajouter à la liste de suivi' })
		.click({ timeout: 30_000 });
	await expect(page.getByRole('rowheader', { name: /FXCO\.AS/ })).toBeVisible();
	await page.getByRole('button', { name: 'Mettre à jour FXCO.AS' }).click();

	await openAdministration(page, 'Fournisseur de données');
	// The section in either language.
	const rates = page.locator('section[aria-labelledby="rates"]');
	await expect(page.getByRole('region', { name: 'Cours de change en CHF' })).toBeVisible();
	const [, last] = sessions('refresh/eod/EURCHF.FOREX');
	const eur = page.locator('[data-rate="EUR"]');
	const usd = page.locator('[data-rate="USD"]');
	// The page follows the run under way and reads the rates again when it ends.
	// Its text in full when it fails.
	await expect(rates).toContainText('0,9421', { timeout: 60_000 });
	await expect(eur.getByRole('rowheader')).toHaveText('EUR');
	await expect(eur.getByRole('cell')).toHaveText(['0,9421', last]);
	await expect(usd.getByRole('cell')).toHaveText(['0,8815', last]);
	await expect(rates.getByRole('columnheader', { name: 'CHF pour une unité' })).toBeVisible();
	// The run of one brought the sessions of the closes and the rates (E04-REQ-60).
	const [first] = sessions('refresh/eod/FXCO.AS');
	const brought = page.locator('[data-sessions]').first();
	await expect(brought).toHaveText(`du ${first} au ${last}`);
	await expectSoundPage(page);

	await page.getByLabel('Langue').selectOption('en');
	await expect(page.getByRole('heading', { name: 'Exchange rates to CHF' })).toBeVisible();
	await expect(rates.getByRole('columnheader', { name: 'CHF for one unit' })).toBeVisible();
	await expect(brought).toHaveText(`${first} to ${last}`);
	await expect(page.locator('[data-length]')).toContainText(
		'one request for the rate of each of the 2 currencies in use'
	);
	await page.getByLabel('Language').selectOption('fr');

	// Out of the watchlist: no currency other than CHF is in use any more.
	await menu.getByRole('link', { name: 'Liste de suivi' }).click();
	await page.getByRole('button', { name: 'Retirer FXCO.AS de la liste de suivi' }).click();
	await expect(page.getByText(/^FXCO\.AS n'est plus dans la liste de suivi/)).toBeVisible();
	await openAdministration(page, 'Fournisseur de données');
	await expect(
		page.getByText("Aucun titre suivi ou étudié n'est coté ni ne publie ses comptes", {
			exact: false
		})
	).toBeVisible();
});
