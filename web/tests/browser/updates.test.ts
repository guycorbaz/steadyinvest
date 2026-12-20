// Anna chooses "Update now" in two windows: one run goes, the other is refused. The page lists both
// runs of this installation, the cause of the security that the stand-in for EODHD does not know,
// and the calls of the day (E04-REQ-01, 02, 11, 19 and 20).
import { expect, test } from '@playwright/test';
import { expectSoundPage, failOnErrors, openAdministration, PASSWORD, signIn } from './page';

test('an administrator updates by hand, one run at a time, and reads the log', async ({
	browser
}) => {
	const context = await browser.newContext();
	const first = await context.newPage();
	failOnErrors(first);
	await first.goto('/');
	await signIn(first, 'Anna', PASSWORD);
	await openAdministration(first, 'Fournisseur de données');
	const second = await context.newPage();
	failOnErrors(second);
	await second.goto('/provider');

	// EXMPL.SW takes two requests and HAND.SW one, whose split feed is unknown: with a pause of a
	// second, the run lasts longer than the two clicks.
	const windows = [first, second];
	const button = (page: (typeof windows)[0]) =>
		page.getByRole('button', { name: 'Mettre à jour maintenant' });
	for (const page of windows) await expect(button(page)).toBeEnabled();
	await Promise.all(windows.map((page) => button(page).click()));
	const refused = 'Une mise à jour est en cours.';
	const done = 'La mise à jour est terminée. Titres mis à jour : 1 ; non mis à jour : 1.';
	const seen = async (text: string) => {
		const counts = windows.map((page) => page.getByText(text, { exact: true }).count());
		return (await Promise.all(counts)).reduce((a, b) => a + b);
	};
	await expect.poll(() => seen(refused), { timeout: 30_000 }).toBe(1);
	await expect.poll(() => seen(done), { timeout: 30_000 }).toBe(1);

	// The run of `provider.test.ts`, and this one above it.
	await first.reload();
	const rows = first.getByRole('row');
	await expect(rows).toHaveCount(3);
	const moment = /^\s*\d\d\.\d\d\.\d{4} \d\d:\d\d\s*$/;
	await expect(rows.nth(1).getByRole('cell')).toHaveText([moment, moment, 'à la main', '1', /^1/, '3']);
	await expect(rows.nth(2).getByRole('cell')).toHaveText([moment, moment, 'à la main', '0', '0', '0']);
	await rows.nth(1).locator('summary').click();
	await expect(first.getByText('Liste des splits, symbole inconnu : HAND.SW')).toBeVisible();

	const used = first.getByText(/^\d+ appels utilisés aujourd'hui sur 10\D000\./);
	await expect(used).toBeVisible();
	await first.getByRole('spinbutton', { name: 'Appels par jour' }).fill('500');
	await first.getByRole('button', { name: 'Enregistrer le budget' }).click();
	await expect(first.getByText('Le budget est enregistré.')).toBeVisible();
	await expect(first.getByText(/^\d+ appels utilisés aujourd'hui sur 500\./)).toBeVisible();
	await expectSoundPage(first);

	// On a phone, the table scrolls in its own frame.
	await first.setViewportSize({ width: 390, height: 844 });
	expect(await first.evaluate(() => document.documentElement.scrollWidth)).toBeLessThanOrEqual(390);
	await expectSoundPage(first);
	await context.close();
});
