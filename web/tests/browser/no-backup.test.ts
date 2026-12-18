// The backup folder belongs to someone else or is full: the administrator sees the reason.
import { expect, test } from '@playwright/test';
import { openAdministration, PASSWORD, signIn } from './page';

const reason = process.env.REASON;

test('a failed backup is shown with its reason', async ({ page }) => {
	await page.goto('/');
	await signIn(page, 'Anna', PASSWORD);
	await openAdministration(page, 'Sauvegardes');
	await page.getByRole('button', { name: 'Sauvegarder maintenant' }).click();
	const failed = page.getByText(new RegExp(`^La sauvegarde a échoué.*${reason}`));
	await expect(failed).toBeVisible({ timeout: 60_000 });
	await expect(page.getByText(new RegExp(`^Dernière sauvegarde.*échouée.*${reason}`))).toBeVisible();
});
