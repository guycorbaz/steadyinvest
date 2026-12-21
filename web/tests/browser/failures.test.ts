// A failed update keeps the last dated price and says why (epic 4, story 4). The stand-in for EODHD
// closes the connection of every price request of a run for CUT.SW (`eodhd-stand-in.Caddyfile`),
// whose last session, 30.11.2026, is always more than 7 days old: whatever the hour of the test,
// the watchlist, the study and its verdict bar mark the date stale and give the cause, in both
// languages (E04-REQ-42, 43, 50, 51). Then a run stopped by the day's budget says so above the
// log (E04-REQ-44); a reached limit of EODHD would stop the shared installation for the day, so
// that stop is checked in `crates/services/tests/updates.rs`.
import { expect, test } from '@playwright/test';
import { expectSoundPage, failOnErrors, openAdministration, PASSWORD, signIn } from './page';

test('a failed update keeps the dated price and says why', async ({ page }) => {
	test.setTimeout(120_000);
	failOnErrors(page);
	await page.goto('/');
	await signIn(page, 'Anna', PASSWORD);
	const menu = page.getByRole('navigation');
	// Anna writes numbers as 1 234,56 since `studies.test.ts`.

	// The fetch reads every session; the study comes from it.
	await menu.getByRole('link', { name: 'Études' }).click();
	await page.getByRole('link', { name: 'Nouvelle étude' }).click();
	const fromFetch = page.getByRole('region', { name: "À partir des données d'EODHD" });
	await fromFetch.getByLabel('Symbole avec le suffixe de sa bourse').fill('CUT.SW');
	await fromFetch.getByRole('button', { name: 'Chercher la société' }).click();
	await fromFetch.getByRole('button', { name: "Créer l'étude" }).click({ timeout: 30_000 });
	await expect(page.getByRole('heading', { level: 1 })).toHaveText('Cut Example SA');
	const study = page.url();
	await expect(page.getByText('118,20 CHF du 30.11.2026, périmé', { exact: true })).toBeVisible();

	// "Update" on the watchlist: the split feed answers, the prices do not.
	await menu.getByRole('link', { name: 'Liste de suivi' }).click();
	await page.getByRole('button', { name: 'Mettre à jour CUT.SW' }).click();
	await expect(
		page.getByRole('alert').filter({ hasText: "CUT.SW n'est pas mis à jour : EODHD ne répond pas." })
	).toBeVisible({ timeout: 30_000 });
	await page.reload();
	// Each line of the table is a group of rows of its own; HAND.SW, which EODHD does not know,
	// says its own cause.
	const line = page.locator('tbody').filter({ hasText: 'CUT.SW' });
	const failed = line.locator('[data-update-failed]');
	await expect(failed).toHaveText('Dernière mise à jour échouée : EODHD ne répond pas');
	await expect(page.getByRole('cell', { name: '30.11.2026, périmé' })).toBeVisible();
	await expectSoundPage(page);
	// On a phone, the card says it too.
	await page.setViewportSize({ width: 390, height: 844 });
	const card = page.locator('[data-card]').filter({ hasText: 'CUT.SW' });
	await expect(card).toContainText('118,20 CHF du 30.11.2026, périmé');
	await expect(card).toContainText('Dernière mise à jour échouée : EODHD ne répond pas');
	await page.setViewportSize({ width: 1280, height: 720 });

	// The study keeps its price and date; the verdict bar gives the cause beside it.
	await page.goto(study);
	await expect(page.getByText('118,20 CHF du 30.11.2026, périmé', { exact: true })).toBeVisible();
	const bar = page.getByRole('region', { name: "Verdict de l'étude" });
	await expect(bar.locator('[data-update-failed]')).toHaveText(
		'Dernière mise à jour échouée : EODHD ne répond pas'
	);
	await expectSoundPage(page);
	await page.getByLabel('Langue').selectOption('en');
	await expect(page.getByText('118,20 CHF of 30.11.2026, stale', { exact: true })).toBeVisible();
	await expect(page.getByRole('region', { name: 'Verdict of the study' }).locator('[data-update-failed]')).toHaveText(
		'Last update failed: EODHD does not answer'
	);
	await page.goto('/watchlist');
	await expect(failed).toHaveText('Last update failed: EODHD does not answer');
	await expect(page.getByRole('cell', { name: '30.11.2026, stale' })).toBeVisible();

	// A budget of one call, already used today: "Update now" stops before any request, and the
	// page says so above the log, in English then in French. The budget goes back to 500.
	await openAdministration(page, 'Data provider');
	const budget = page.getByRole('spinbutton', { name: 'Calls a day' });
	const saveBudget = async (calls: string) => {
		await budget.fill(calls);
		await page.getByRole('button', { name: 'Save the budget' }).click();
		await expect(page.getByText('The budget is saved.')).toBeVisible();
	};
	await saveBudget('1');
	await page.getByRole('button', { name: 'Update now' }).click();
	const stop = page.locator('[data-last-stop]');
	await expect(stop).toHaveText("Last update stopped before its end: daily budget reached.", {
		timeout: 30_000
	});
	await expectSoundPage(page);
	await page.getByLabel('Language').selectOption('fr');
	await expect(stop).toHaveText(
		"La dernière mise à jour s'est arrêtée avant la fin : budget du jour atteint."
	);
	await page.getByRole('spinbutton', { name: 'Appels par jour' }).fill('500');
	await page.getByRole('button', { name: 'Enregistrer le budget' }).click();
	await expect(page.getByText('Le budget est enregistré.')).toBeVisible();
});
