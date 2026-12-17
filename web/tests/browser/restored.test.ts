// A new installation after the restore of the backup of `backups.test.ts`.
import { expect, test } from '@playwright/test';
import { PASSWORD, signIn } from './page';

test.use({ ignoreHTTPSErrors: true });

test('the accounts and the settings of the backup are back', async ({ page }) => {
	await page.goto('/');
	await signIn(page, 'Anna', PASSWORD);
	await expect(page.getByRole('heading')).toHaveText('Bienvenue, Anna');
	await page.getByRole('link', { name: 'Comptes' }).click();
	for (const name of ['Anna', 'Ben', 'Chloe', 'Dora', 'Eve', 'Fred']) {
		await expect(page.getByRole('listitem').filter({ hasText: name })).toHaveCount(1);
	}
	await page.getByRole('link', { name: 'E-mail' }).click();
	await expect(page.getByLabel('Serveur SMTP')).toHaveValue('mailbox');
	// No backup contains the SMTP password: this machine does not have it.
	await expect(page.getByText('Un mot de passe est enregistré.')).toHaveCount(0);
	await expect(page.getByLabel('Mot de passe SMTP')).toHaveAttribute('required');
});
