// Anna makes a backup and takes it away. `test-image.sh` restores it later.
import { expect, test } from '@playwright/test';
import { expectSoundPage, failOnErrors, openAdministration, PASSWORD, signIn } from './page';

test('an administrator makes a backup and downloads it', async ({ browser }) => {
	const page = await (await browser.newContext()).newPage();
	failOnErrors(page);
	await page.goto('/');
	await signIn(page, 'Anna', PASSWORD);
	await openAdministration(page, 'Sauvegardes');
	await expect(page.getByRole('heading', { level: 1 })).toHaveText('Sauvegardes');
	await page.getByRole('button', { name: 'Sauvegarder maintenant' }).click();
	// The page follows the backup until it ends: a loaded machine may take a while.
	await expect(page.getByText('La sauvegarde est faite.')).toBeVisible({ timeout: 60_000 });
	// E04-REQ-119 — the message holds the link of that backup, the one listed as requested.
	const made = page.getByRole('status').getByRole('link', { name: 'La télécharger' });
	const fromMessage = page.waitForEvent('download');
	await made.click();
	const madeName = (await fromMessage).suggestedFilename();
	expect(madeName).toMatch(/^steadyinvest-\d{8}-\d{6}-requested\.backup$/);
	await expect(page.getByText(/^Dernière sauvegarde.*réussie\.$/)).toBeVisible();
	const requested = page.getByRole('listitem').filter({ hasText: 'à la demande' });
	await expect(requested).toHaveCount(1);
	await expectSoundPage(page);
	const nightly = page.getByRole('listitem').filter({ hasText: 'nocturne' });
	for (const [item, kind] of [
		[nightly, 'nightly'],
		[requested, 'requested']
	] as const) {
		const coming = page.waitForEvent('download');
		await item.getByRole('link').click();
		const download = await coming;
		const name = download.suggestedFilename();
		expect(name).toMatch(new RegExp(`^steadyinvest-\\d{8}-\\d{6}-${kind}\\.backup$`));
		if (kind === 'requested') expect(name).toBe(madeName);
		await download.saveAs(`${process.env.DOWNLOADS}/${name}`);
	}
	await page.context().close();
});
