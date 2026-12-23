// Shared studies, story 16 — a member deletes a study completely (E03-REQ-205 to 216). Anna
// (administrator, French) creates a throwaway empty study of SUPPR.SW, which no other test uses;
// Rosa (read-only, made by `portfolio.test.ts`) sees no « Supprimer l'étude », nor does a phone.
// Anna opens the dialog, reads that the deletion is final, finds the button inactive until she types
// the symbol, deletes the study with a reason, lands on the Studies list that says so, and reads
// the line in Administration › Journal. Whatever fails on the way, the end deletes the study.
import { expect, test, type Page } from '@playwright/test';
import { expectSoundPage, failOnErrors, openAdministration, PASSWORD, signIn, speak } from './page';

const SYMBOL = 'SUPPR.SW';
const DAY = /\d\d\.\d\d\.\d{4}/.source;
const origin = () => ({ origin: process.env.STEADYINVEST_URL! });

async function existing(page: Page): Promise<string | null> {
	const answer = await page.request.get('/app/studies');
	expect(answer.ok()).toBe(true);
	const lines: { id: string; symbol: string }[] = (await answer.json()).studies;
	return lines.find((l) => l.symbol === SYMBOL)?.id ?? null;
}

/** No study of SUPPR.SW, as the tests that follow expect. */
async function leaveAsFound(page: Page) {
	const id = await existing(page);
	if (!id) return;
	const deleted = await page.request.post(`/app/studies/${id}/deletion`, {
		headers: origin(),
		data: { symbol: SYMBOL, reason: 'test' }
	});
	expect.soft(deleted.ok(), 'deletion at the end').toBe(true);
}

test('a member deletes a study with its symbol typed again, and the log says so', async ({ page, browser }) => {
	test.setTimeout(120_000);
	failOnErrors(page);
	await page.setViewportSize({ width: 1280, height: 900 });
	await page.goto('/');
	await signIn(page, 'Anna', PASSWORD);
	await speak(page, 'fr');
	await leaveAsFound(page);
	try {
		await walk(page, browser);
	} finally {
		// Never hides the failure of the walk: a failure here is soft.
		await leaveAsFound(page).catch((e) => expect.soft(String(e)).toBe(''));
	}
	expect(await existing(page)).toBeNull();
});

async function walk(page: Page, browser: import('@playwright/test').Browser) {
	const created = await page.request.post('/app/studies', {
		headers: origin(),
		data: { ticker: SYMBOL, empty: true, currency: 'CHF', company_name: 'Suppression Example SA' }
	});
	expect(created.ok()).toBe(true);
	const id: string = (await created.json()).id;
	await page.goto(`/studies/${id}`);
	await expect(page.getByRole('heading', { level: 1 })).toHaveText('Suppression Example SA');
	const remove = page.getByRole('button', { name: "Supprimer l'étude", exact: true });
	await expect(remove).toBeVisible();
	// E03-REQ-213 — not on a phone, like every entry.
	await page.setViewportSize({ width: 390, height: 844 });
	await expect(remove).toBeHidden();
	await page.setViewportSize({ width: 1280, height: 900 });

	// E03-REQ-206, 213 — a read-only member reads the study without the button.
	const rosa = await (await browser.newContext()).newPage();
	try {
		failOnErrors(rosa);
		await rosa.goto('/');
		await signIn(rosa, 'Rosa', PASSWORD);
		await speak(rosa, 'fr');
		await rosa.goto(`/studies/${id}`);
		await expect(rosa.getByRole('heading', { level: 1 })).toHaveText('Suppression Example SA');
		await expect(rosa.getByRole('button', { name: "Supprimer l'étude", exact: true })).toHaveCount(0);
	} finally {
		await rosa.context().close();
	}

	// E03-REQ-209 — the dialog says that it is final; its button waits for the symbol.
	await remove.click();
	const dialog = page.getByRole('dialog', { name: `Supprimer l'étude de ${SYMBOL} ?` });
	await expect(dialog).toBeVisible();
	await expect(dialog).toContainText('La suppression est définitive');
	await expect(dialog).toContainText("Seule la restauration d'une sauvegarde faite avant la suppression ramène l'étude.");
	const confirm = dialog.getByRole('button', { name: 'Supprimer définitivement' });
	await expect(confirm).toHaveAttribute('aria-disabled', 'true');
	await expect(dialog.locator('[data-reason]')).toHaveText("Tapez d'abord le symbole");
	await expectSoundPage(page);
	// Escape closes it, and nothing is deleted.
	await page.keyboard.press('Escape');
	await expect(dialog).toHaveCount(0);
	await expect(remove).toBeFocused();
	expect(await existing(page)).toBe(id);

	await remove.click();
	await dialog.getByLabel(`Pour confirmer, tapez le symbole ${SYMBOL}`).fill(' suppr.sw ');
	await expect(dialog.locator('[data-reason]')).toHaveText("Donnez d'abord une raison");
	await dialog.getByLabel('Raison (obligatoire, 500 caractères au plus)').fill('Créée par erreur');
	await expect(confirm).not.toHaveAttribute('aria-disabled');
	await confirm.click();

	// E03-REQ-213 — the Studies list says so, without the study.
	await expect(page).toHaveURL(/\/studies$/);
	await expect(page.locator('[data-deleted]')).toHaveText(`L'étude de ${SYMBOL} est supprimée.`);
	await expect(page.getByRole('row').filter({ hasText: SYMBOL })).toHaveCount(0);
	expect(await existing(page)).toBeNull();
	expect((await page.request.get(`/app/studies/${id}`)).status()).toBe(404);
	// Said once: away and back through the history, the message does not come again.
	await page.getByRole('navigation').getByRole('link', { name: 'Liste de suivi' }).click();
	await expect(page).toHaveURL(/\/watchlist$/);
	await page.goBack();
	await expect(page).toHaveURL(/\/studies$/);
	await expect(page.getByRole('heading', { level: 1 })).toHaveText('Études');
	await expect(page.locator('[data-deleted]')).toHaveCount(0);

	// E03-REQ-211 — one line of the log, in both languages.
	await openAdministration(page, 'Journal');
	await expect(page.getByRole('heading', { level: 1 })).toHaveText('Journal');
	const line = page.locator('[data-log-line]').filter({ hasText: SYMBOL }).first();
	await expect(line).toHaveText(
		new RegExp(`^Étude ${SYMBOL.replace('.', '\\.')} supprimée par Anna le ${DAY}, raison : Créée par erreur$`)
	);
	await expectSoundPage(page);
	await speak(page, 'en');
	await expect(line).toHaveText(
		new RegExp(`^Study ${SYMBOL.replace('.', '\\.')} deleted by Anna on ${DAY}, reason: Créée par erreur$`)
	);
	await speak(page, 'fr');
}
