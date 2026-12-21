// A failed update keeps the last dated price and says why (epic 4, story 4). The stand-in for EODHD
// closes the connection of every price request of a run for CUT.SW (`eodhd-stand-in.Caddyfile`),
// whose last session, 30.11.2026, is always more than 7 days old: whatever the hour of the test,
// the study, its verdict bar and the watchlist mark the date stale and give the cause, in both
// languages, and a line updated without failure gives none (E04-REQ-42, 43, 50, 51). HAND.SW,
// whose prices EODHD does not know, is marked "not found" after 7 runs in a row (E04-REQ-49).
// Then a run stopped by the day's budget says so above the log until a run ends without a stop
// (E04-REQ-44); a reached limit of EODHD would stop the shared installation for the day, so that
// stop is checked in `crates/services/tests/updates.rs`. With the calls of the day at the budget,
// an update asked by hand is refused at once, under its button, with the count (E04-REQ-115).
import { expect, test } from '@playwright/test';
import { expectSoundPage, failOnErrors, openAdministration, PASSWORD, signIn } from './page';

// Whatever happened, the later tests meet the budget of 500 and Anna's French: the test ends by
// saving them, so only a failed test needs this.
test.afterEach(async ({ browser }, testInfo) => {
	if (testInfo.status === testInfo.expectedStatus) return;
	testInfo.setTimeout(testInfo.timeout + 60_000);
	const page = await (await browser.newContext()).newPage();
	await page.goto('/');
	await signIn(page, 'Anna', PASSWORD);
	await page.goto('/provider');
	const language = page.getByLabel(/^(Langue|Language)$/);
	await language.selectOption('fr');
	await page.getByRole('spinbutton', { name: 'Appels par jour' }).fill('500');
	await page.getByRole('button', { name: 'Enregistrer le budget' }).click();
	await expect(page.getByText('Le budget est enregistré.')).toBeVisible();
	await page.context().close();
});

test('a failed update keeps the dated price and says why', async ({ page }) => {
	test.setTimeout(600_000);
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

	// "Refresh price" fails: the page says why, and the verdict bar gives the cause at once.
	const bar = page.getByRole('region', { name: "Verdict de l'étude" });
	const barFailed = bar.locator('[data-update-failed]');
	await expect(barFailed).toHaveCount(0);
	await page.getByRole('button', { name: 'Actualiser le cours' }).first().click();
	const cutFailed = "CUT.SW n'est pas mis à jour : EODHD ne répond pas.";
	await expect(page.getByRole('alert').filter({ hasText: cutFailed })).toBeVisible({
		timeout: 30_000
	});
	await expect(barFailed).toHaveText('Dernière mise à jour échouée : EODHD ne répond pas');
	await expect(page.getByText('118,20 CHF du 30.11.2026, périmé', { exact: true })).toBeVisible();
	await expectSoundPage(page);

	// "Update" on the watchlist: the split feed answers, the prices do not.
	await menu.getByRole('link', { name: 'Liste de suivi' }).click();
	await page.getByRole('button', { name: 'Mettre à jour CUT.SW' }).click();
	await expect(page.getByRole('alert').filter({ hasText: cutFailed })).toBeVisible({
		timeout: 30_000
	});
	await page.reload();
	// Each line of the table is a group of rows of its own; HAND.SW, which EODHD does not know,
	// says its own cause.
	const line = (symbol: string) => page.locator('tbody').filter({ hasText: symbol });
	const failed = line('CUT.SW').locator('[data-update-failed]');
	await expect(failed).toHaveText('Dernière mise à jour échouée : EODHD ne répond pas');
	await expect(page.getByRole('cell', { name: '30.11.2026, périmé' })).toBeVisible();
	// EXMPL.SW, updated without failure by the earlier runs, gives no cause.
	await expect(line('EXMPL.SW').getByRole('rowheader')).toBeVisible();
	await expect(line('EXMPL.SW').locator('[data-update-failed], [data-not-found]')).toHaveCount(0);
	await expectSoundPage(page);
	// On a phone, the card says it too.
	await page.setViewportSize({ width: 390, height: 844 });
	const card = page.locator('[data-card]').filter({ hasText: 'CUT.SW' });
	await expect(card).toContainText('118,20 CHF du 30.11.2026, périmé');
	await expect(card).toContainText('Dernière mise à jour échouée : EODHD ne répond pas');
	await page.setViewportSize({ width: 1280, height: 720 });

	// HAND.SW: each run of it so far answered "unknown ticker". "Update" again until 7 runs in a
	// row did (the earlier tests ran it 4 to 5 times): the line says since when.
	const notFound = line('HAND.SW').locator('[data-not-found]');
	const updateHand = page.getByRole('button', { name: 'Mettre à jour HAND.SW' });
	for (let run = 0; run < 7 && (await notFound.count()) === 0; run++) {
		const answered = page.waitForResponse((r) => r.url().includes('/securities/update'));
		await updateHand.click();
		expect((await answered).status()).toBe(200);
		await expect(updateHand).not.toHaveAttribute('aria-disabled', 'true');
	}
	await expect(notFound).toHaveText(
		/^Introuvable chez le fournisseur depuis le \d\d\.\d\d\.\d{4}\. Les mises à jour de tous les titres le laissent de côté/
	);
	await expectSoundPage(page);

	// The study keeps its price and date; the verdict bar gives the cause beside it.
	await page.goto(study);
	await expect(page.getByText('118,20 CHF du 30.11.2026, périmé', { exact: true })).toBeVisible();
	await expect(barFailed).toHaveText('Dernière mise à jour échouée : EODHD ne répond pas');
	await page.getByLabel('Langue').selectOption('en');
	await expect(page.getByText('118,20 CHF of 30.11.2026, stale', { exact: true })).toBeVisible();
	await expect(
		page.getByRole('region', { name: 'Verdict of the study' }).locator('[data-update-failed]')
	).toHaveText('Last update failed: EODHD does not answer');
	await page.goto('/watchlist');
	await expect(failed).toHaveText('Last update failed: EODHD does not answer');
	await expect(page.getByRole('cell', { name: '30.11.2026, stale' })).toBeVisible();
	await expect(notFound).toContainText('Not found by the provider since');

	// A budget of one call more than those used today: an update of all securities needs more than
	// one request (two for each of EXMPL.SW, SPLT.SW and CUT.SW), so "Update now" starts and stops
	// with the budget, and the page says so above the log, in English then in French. The calls
	// of the day go back to 0 at 00:00 UTC: near it, the test waits for the new day first, so
	// that the count it reads holds until the end, whatever the hour of the test.
	const toMidnight = await page.evaluate(() => {
		const now = new Date();
		return Date.UTC(now.getUTCFullYear(), now.getUTCMonth(), now.getUTCDate() + 1) - now.getTime();
	});
	if (toMidnight < 180_000) await page.waitForTimeout(toMidnight + 5_000);
	await openAdministration(page, 'Data provider');
	const calls = page.getByText(/ calls used today\./);
	const counts = async () => /^(.+) of (.+) calls used today\./.exec((await calls.textContent()) ?? '');
	const used = Number(((await counts())?.[1] ?? '').replace(/\D/g, ''));
	const budget = page.getByRole('spinbutton', { name: 'Calls a day' });
	await budget.fill(String(used + 1));
	await page.getByRole('button', { name: 'Save the budget' }).click();
	await expect(page.getByText('The budget is saved.')).toBeVisible();
	await page.getByRole('button', { name: 'Update now' }).click();
	const stop = page.locator('[data-last-stop]');
	await expect(stop).toHaveText('Last update stopped before its end: daily budget reached.', {
		timeout: 30_000
	});
	await expectSoundPage(page);

	// E04-REQ-115 — the calls now reach the budget: "Update now" is refused at once, under the
	// button, with the counts as the page writes them, and no update is listed.
	await expect.poll(async () => (await counts())?.[1]).toBe((await counts())?.[2]);
	const reached = await counts();
	const spent = `Daily budget reached: ${reached?.[1]} calls of ${reached?.[2]}.`;
	const rows = await page.getByRole('row').count();
	await page.getByRole('button', { name: 'Update now' }).click();
	await expect(page.getByRole('alert').filter({ hasText: spent })).toBeVisible();
	await page.reload();
	await expect(page.getByRole('row')).toHaveCount(rows);
	// On the watchlist, under "Update all securities" and under the line of CUT.SW.
	await page.goto('/watchlist');
	await page.getByRole('button', { name: 'Update all securities' }).click();
	await expect(page.locator('[data-refusal]')).toContainText(spent);
	await page.getByRole('button', { name: 'Update CUT.SW' }).click();
	await expect(line('CUT.SW').locator('[data-refusal]')).toContainText(spent);
	await expect(page.locator('[data-refusal]:visible')).toHaveCount(1);
	await expectSoundPage(page);
	await openAdministration(page, 'Data provider');
	await page.getByLabel('Language').selectOption('fr');
	await expect(stop).toHaveText(
		"La dernière mise à jour s'est arrêtée avant la fin : budget du jour atteint."
	);
	// The budget goes back to 500; the next update ends without a stop, and the sentence goes.
	await page.getByRole('spinbutton', { name: 'Appels par jour' }).fill('500');
	await page.getByRole('button', { name: 'Enregistrer le budget' }).click();
	await expect(page.getByText('Le budget est enregistré.')).toBeVisible();
	await page.getByRole('button', { name: 'Mettre à jour maintenant' }).click();
	await expect(page.getByText(/^La mise à jour est terminée/)).toBeVisible({ timeout: 90_000 });
	await expect(stop).toHaveCount(0);
});
