// Anna after the command on the machine gave her account a temporary password.
import { expect, test } from '@playwright/test';
import { choosePassword, failOnErrors, PASSWORD, signIn } from './page';

test.use({ ignoreHTTPSErrors: true }); // the proxy of the test signs its own certificate

test('the temporary password of the command opens the account again', async ({ page }) => {
	failOnErrors(page);
	await page.goto('/');
	await signIn(page, 'Anna', PASSWORD);
	await expect(page.getByRole('alert')).toHaveText('The name or the password is wrong.');
	await page.getByLabel('Language').selectOption('fr');
	await page.getByLabel('Langue').selectOption('en');
	await signIn(page, 'Anna', process.env.TEMPORARY_PASSWORD ?? '');
	await choosePassword(page, PASSWORD);
	await expect(page.getByRole('heading')).toHaveText('Welcome, Anna');
});
