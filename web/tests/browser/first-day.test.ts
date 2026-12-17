// The first day of an installation, in a browser set to French.
import AxeBuilder from '@axe-core/playwright';
import { expect, test, type Page } from '@playwright/test';

const PASSWORD = 'correct horse battery';
const code = process.env.SETUP_CODE ?? '';

test.describe.configure({ mode: 'serial' });

/** Accessibility, and nothing that the content rules of the page blocked. */
async function expectSoundPage(page: Page) {
	const { violations } = await new AxeBuilder({ page }).analyze();
	expect(violations.map((v) => `${v.id}: ${v.nodes.map((n) => n.target).join(' ')}`)).toEqual([]);
}

test.beforeEach(({ page }) => {
	page.on('console', (m) => {
		if (/Content Security Policy/i.test(m.text())) throw new Error(m.text());
	});
	page.on('pageerror', (e) => {
		throw e;
	});
});

test('the first administrator is created with the code of the log', async ({ page }) => {
	await page.goto('/');
	// E02-REQ-38: English first, even in a French browser.
	await expect(page.getByRole('heading')).toHaveText('Create the first administrator');
	await expect(page.locator('html')).toHaveAttribute('lang', 'en');
	await expectSoundPage(page);

	await page.getByLabel('Language').selectOption('fr');
	await expect(page.getByRole('heading')).toHaveText('Créer le premier administrateur');
	await expect(page.locator('html')).toHaveAttribute('lang', 'fr');
	await page.getByLabel('Language').or(page.getByLabel('Langue')).selectOption('en');

	const fill = async (typed: string, again = PASSWORD) => {
		await page.getByLabel('Setup code').fill(typed);
		await page.getByLabel('Name').fill('Anna');
		await page.getByLabel('Password', { exact: true }).fill(PASSWORD);
		await page.getByLabel('Confirm the password').fill(again);
		await page.getByRole('button', { name: 'Create the account' }).click();
	};
	await fill('AAAAA-AAAAA-AAAAA-AAAAA');
	await expect(page.getByRole('alert')).toContainText('This is not the setup code');
	await fill(code, 'something else');
	await expect(page.getByRole('alert')).toContainText('The two passwords are different');
	await expectSoundPage(page);
	await fill(code);
	await expect(page.getByRole('heading')).toHaveText('Welcome, Anna');
	await expect(page.getByText('Your access level: administrator')).toBeVisible();
	await expect(page.getByRole('main')).toBeFocused();
	await expectSoundPage(page);
});

test('the member signs in, chooses French and finds it again', async ({ page, browser }) => {
	await page.goto('/');
	const signIn = async (on: Page, password: string) => {
		await on.getByLabel('Name').fill('anna');
		await on.getByLabel('Password').fill(password);
		await on.getByRole('button', { name: 'Sign in' }).click();
	};
	await signIn(page, 'wrong password');
	await expect(page.getByRole('alert')).toHaveText('The name or the password is wrong.');
	await expectSoundPage(page);
	await signIn(page, PASSWORD);
	await expect(page.getByRole('heading')).toHaveText('Welcome, Anna');

	await page.getByLabel('Language').selectOption('fr');
	await expect(page.getByRole('heading')).toHaveText('Bienvenue, Anna');
	await page.reload();
	await expect(page.getByRole('heading')).toHaveText('Bienvenue, Anna');

	// An address that does not exist keeps the member signed in.
	await page.goto('/nowhere');
	await expect(page.getByRole('heading')).toHaveText("Il n'y a pas de page à cette adresse");

	await page.getByRole('button', { name: 'Se déconnecter' }).click();
	await expect(page.getByRole('heading')).toHaveText('Connexion');

	// The choice belongs to the account: another browser starts in English and then shows French.
	const other = await browser.newPage();
	await other.goto('/');
	await signIn(other, PASSWORD);
	await expect(other.getByRole('heading')).toHaveText('Bienvenue, Anna');
	await other.close();
});

test('a language chosen before signing in becomes the choice of the member', async ({ page }) => {
	await page.goto('/');
	await page.getByLabel('Language').selectOption('fr');
	await page.getByLabel('Langue').selectOption('en'); // Anna's account says French
	await page.getByLabel('Name').fill('Anna');
	await page.getByLabel('Password').fill(PASSWORD);
	await page.getByRole('button', { name: 'Sign in' }).click();
	await expect(page.getByRole('heading')).toHaveText('Welcome, Anna');
	await page.reload();
	await expect(page.getByRole('heading')).toHaveText('Welcome, Anna');

	// The session ends elsewhere: the next change says so and asks to sign in again.
	await page.context().clearCookies();
	await page.getByLabel('Language').selectOption('fr');
	await expect(page.getByRole('heading')).toHaveText('Sign in');
	await expect(page.getByRole('alert')).toHaveText('Your session has ended. Sign in again.');

	// Back to French for the next installation test.
	await page.getByLabel('Language').selectOption('fr');
	await page.getByLabel('Nom').fill('Anna');
	await page.getByLabel('Mot de passe').fill(PASSWORD);
	await page.getByRole('button', { name: 'Se connecter' }).click();
	await expect(page.getByRole('heading')).toHaveText('Bienvenue, Anna');
});

test('a server that does not answer is named, and the page recovers', async ({ page }) => {
	await page.route('**/app/state', (route) => route.abort());
	await page.goto('/');
	await expect(page.getByRole('alert')).toHaveText('The server does not answer. Try again in a moment.');
	await page.unroute('**/app/state');
	await page.getByRole('button', { name: 'Try again' }).click();
	await expect(page.getByRole('heading')).toHaveText('Sign in');
});
