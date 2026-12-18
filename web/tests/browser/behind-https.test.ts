// The member of `first-day.test.ts`, now behind a proxy that adds HTTPS.
import { expect, test } from '@playwright/test';
import { openAdministration } from './page';

test.use({ ignoreHTTPSErrors: true }); // the proxy of the test signs its own certificate

test('a member signs in over HTTPS with a secure cookie', async ({ page, context }) => {
	await page.goto('/');
	await page.getByLabel('Name').fill('Anna');
	await page.getByLabel('Password').fill('correct horse battery');
	await page.getByRole('button', { name: 'Sign in' }).click();
	await expect(page.getByRole('heading')).toHaveText('Bienvenue, Anna');
	const [cookie] = await context.cookies();
	expect(cookie).toMatchObject({ name: 'steadyinvest_session', secure: true, httpOnly: true });
	await page.reload();
	await expect(page.getByRole('heading')).toHaveText('Bienvenue, Anna');

	// Here the server trusts the certificate of the mailbox.
	await openAdministration(page, 'E-mail');
	await page.getByLabel('Envoyer à').fill('anna@example.org');
	await page.getByRole('button', { name: 'Envoyer un e-mail de test' }).click();
	await expect(page.getByText("Le serveur SMTP a accepté l'e-mail.")).toBeVisible();
});
