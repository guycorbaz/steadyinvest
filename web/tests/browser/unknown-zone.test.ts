// A saved time zone that the server does not know, written in the database by
// `docker/test-image.sh` as an update of the image could leave it: days count in Europe/Zurich,
// and the watchlist and the study say so (epic 4, stories 3 and 4).
import { expect, test } from '@playwright/test';
import { expectSoundPage, failOnErrors, PASSWORD, signIn } from './page';

test('an unknown saved zone is said where today counts', async ({ page }) => {
	failOnErrors(page);
	await page.goto('/');
	await signIn(page, 'Anna', PASSWORD);
	const said =
		'Le fuseau horaire enregistré Mars/Olympus est inconnu de ce serveur : les jours sont comptés selon Europe/Zurich.';
	const menu = page.getByRole('navigation');
	await menu.getByRole('link', { name: 'Liste de suivi' }).click();
	await expect(page.getByText(said)).toBeVisible();
	// The age of a price still counts: CUT.SW stays stale.
	await expect(page.getByRole('cell', { name: '30.11.2026, périmé' })).toBeVisible();
	await expectSoundPage(page);
	await menu.getByRole('link', { name: 'Études' }).click();
	await page.getByRole('link', { name: 'Cut Example SA' }).click();
	await expect(page.getByText(said)).toBeVisible();
});
