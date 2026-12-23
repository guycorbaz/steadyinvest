// An administrator creates one account for each level, and looks after the e-mail settings.
// Anna exists since `first-day.test.ts`.
import { expect, test, type Browser, type Page } from '@playwright/test';
import {
	choosePassword,
	expectSoundPage,
	failOnErrors,
	openAdministration,
	PASSWORD,
	signIn
} from './page';

test.describe.configure({ mode: 'serial' });

let anna: Page;

test.beforeAll(async ({ browser }) => {
	anna = await (await browser.newContext()).newPage();
	failOnErrors(anna);
	await anna.goto('/');
	await signIn(anna, 'Anna', PASSWORD);
	await anna.getByLabel('Langue').selectOption('en');
	await expect(anna.getByRole('heading')).toHaveText('Welcome, Anna');
});

test.afterAll(async () => {
	await anna.getByLabel('Language').selectOption('fr'); // as the next tests expect it
	await expect(anna.getByRole('button', { name: 'Se déconnecter' })).toBeVisible();
	await anna.context().close();
});

const temporary = () => anna.getByRole('status').locator('.font-mono').innerText();

async function create(name: string, level: string): Promise<string> {
	await anna.getByLabel('Name', { exact: true }).fill(name);
	await anna.getByLabel('Access level', { exact: true }).selectOption(level);
	await anna.getByRole('button', { name: 'Create the account' }).click();
	await expect(anna.getByText(`Temporary password of ${name}`)).toBeVisible();
	return temporary();
}

async function open(browser: Browser, name: string, password: string): Promise<Page> {
	const page = await (await browser.newContext()).newPage();
	failOnErrors(page);
	await page.goto('/');
	await signIn(page, name, password);
	return page;
}

test('each level signs in, and only an administrator sees accounts and settings', async ({
	browser
}) => {
	await openAdministration(anna, 'Accounts');
	await expect(anna.getByRole('heading', { level: 1 })).toHaveText('Accounts');
	for (const [name, level] of [
		['Ben', 'studies'],
		['Chloe', 'read_only'],
		['Dora', 'administrator']
	] as const) {
		const page = await open(browser, name, await create(name, level));
		await expect(page.getByRole('heading')).toHaveText('Choose your password');
		await expectSoundPage(page);
		await page.goto('/accounts'); // nothing else opens before
		await choosePassword(page, PASSWORD);
		const links = page.getByRole('navigation').getByRole('link');
		const manages = level === 'administrator';
		await expect(links).toHaveText([
			'Studies',
			'Watchlist',
			'Portfolio',
			'Proposals',
			'My account'
		]);
		// The administrator's pages are under one disclosure, used with the keyboard alone.
		const menu = page.getByRole('button', { name: 'Administration' });
		await expect(menu).toHaveCount(manages ? 1 : 0);
		if (manages) {
			await expect(menu).toHaveAttribute('aria-expanded', 'false');
			await menu.focus();
			await page.keyboard.press('Enter');
			await expect(menu).toHaveAttribute('aria-expanded', 'true');
			await expect(links).toHaveText([
				'Studies',
				'Watchlist',
				'Portfolio',
				'Proposals',
				'Accounts',
				'Agent keys',
				'E-mail',
				'Backups',
				'Log',
				'Data provider',
				'My account'
			]);
			await expectSoundPage(page);
			await page.keyboard.press('Tab');
			await expect(page.getByRole('link', { name: 'Accounts' })).toBeFocused();
			await page.keyboard.press('Escape');
			await expect(menu).toHaveAttribute('aria-expanded', 'false');
			await expect(menu).toBeFocused();
			await expect(page.getByRole('link', { name: 'Accounts' })).toHaveCount(0);
		}
		if (!manages) {
			for (const path of ['/accounts', '/agent-keys', '/mail', '/backups', '/provider']) {
				await page.goto(path);
				await expect(page.getByRole('alert')).toHaveText('Your access level does not allow this.');
				await expect(page.getByRole('button')).toHaveText(['Sign out']);
			}
		}
		await page.context().close();
	}
	await expectSoundPage(anna);
	await create('Eve', 'studies');
	await anna.getByLabel('Name', { exact: true }).fill('ben');
	await anna.getByRole('button', { name: 'Create the account' }).click();
	await expect(anna.getByText('An account already has this name, open or closed.')).toBeVisible();
});

test('a reset and a closing end the sessions of that member', async ({ browser }) => {
	const ben = await open(browser, 'Ben', PASSWORD);
	await expect(ben.getByRole('heading')).toHaveText('Welcome, Ben');
	anna.once('dialog', (d) => d.accept());
	await anna.getByRole('button', { name: 'Give a temporary password to Ben' }).click();
	await expect(anna.getByText('Temporary password of Ben')).toBeVisible();
	await ben.getByLabel('Language').selectOption('fr');
	await expect(ben.getByRole('heading')).toHaveText('Connexion');
	await ben.context().close();

	anna.once('dialog', (d) => d.dismiss());
	await anna.getByRole('button', { name: 'Close the account of Chloe' }).click();
	await expect(anna.getByLabel('Access level of Chloe')).toBeVisible();
	// Dora takes her own rights away: the page keeps nothing she may no longer use.
	const dora = await open(browser, 'Dora', PASSWORD);
	await openAdministration(dora, 'Accounts');
	await dora.getByLabel('Access level of Dora').selectOption('studies');
	dora.once('dialog', (d) => d.accept());
	await dora.getByRole('button', { name: 'Save the access level of Dora' }).click();
	await expect(dora.getByRole('alert').first()).toHaveText('Your access level does not allow this.');
	await expect(dora.getByRole('listitem')).toHaveCount(0);
	await dora.context().close();

	for (const name of ['Chloe', 'Dora']) {
		anna.once('dialog', (d) => d.accept());
		await anna.getByRole('button', { name: `Close the account of ${name}` }).click();
		await expect(anna.getByRole('listitem').filter({ hasText: name })).toContainText('closed');
	}
	const chloe = await open(browser, 'Chloe', PASSWORD);
	await expect(chloe.getByRole('alert')).toHaveText('The name or the password is wrong.');
	await chloe.context().close();

	// Anna is the only administrator left.
	await anna.getByLabel('Access level of Anna').selectOption('studies');
	anna.once('dialog', (d) => d.accept());
	await anna.getByRole('button', { name: 'Save the access level of Anna' }).click();
	await expect(anna.getByRole('alert').first()).toContainText('This is the only administrator.');
	await expect(anna.getByText('This is the only administrator.')).toBeFocused();
	await expect(anna.getByLabel('Access level of Anna')).toHaveValue('administrator');
	// Choosing changes nothing before it is saved.
	await anna.getByLabel('Access level of Ben').selectOption('read_only');
	await anna.reload();
	await expect(anna.getByLabel('Access level of Ben')).toHaveValue('studies');
	await anna.getByLabel('Access level of Ben').selectOption('read_only');
	await anna.getByRole('button', { name: 'Save the access level of Ben' }).click();
	await expect(anna.getByText('Ben now has this access level: read-only.')).toBeVisible();
	await anna.reload();
	await expect(anna.getByLabel('Access level of Ben')).toHaveValue('read_only');
	await expectSoundPage(anna);
});

test('an administrator who closes their own account learns it', async ({ browser }) => {
	const password = await create('Fred', 'administrator');
	const fred = await open(browser, 'Fred', password);
	await choosePassword(fred, PASSWORD);
	await openAdministration(fred, 'Accounts');
	fred.once('dialog', (d) => d.accept());
	await fred.getByRole('button', { name: 'Close the account of Fred' }).click();
	await expect(fred.getByRole('heading', { level: 1 })).toHaveText('Sign in');
	await expect(fred.getByRole('alert')).toHaveText('Your account is closed.');
	await fred.context().close();
});

test('the e-mail settings are kept, and a test tells why it failed', async () => {
	await openAdministration(anna, 'E-mail');
	await anna.getByLabel('SMTP server').fill('mailbox');
	await anna.getByLabel('Port').fill('1025');
	await expect(anna.getByLabel('SMTP password')).toHaveCount(0); // without a user, no password
	await anna.getByLabel('User').fill('club');
	await anna.getByLabel('SMTP password').fill(process.env.SMTP_PASSWORD ?? '');
	await anna.getByLabel('Sender address').fill('club@example.org');
	await anna.getByRole('button', { name: 'Save' }).click();
	await expect(anna.getByText('The settings are saved.')).toBeVisible();
	await anna.reload();
	await expect(anna.getByLabel('SMTP server')).toHaveValue('mailbox');
	await expect(anna.getByLabel('SMTP password')).toHaveValue('');
	await expect(anna.getByText('A password is saved.')).toBeVisible();
	// The saved password does not go to another server.
	await anna.getByLabel('SMTP server').fill('elsewhere');
	await anna.getByRole('button', { name: 'Save' }).click();
	await expect(anna.getByText('Type the password of this user.')).toBeVisible();
	await anna.getByLabel('SMTP server').fill('mailbox');
	await anna.getByRole('button', { name: 'Save' }).click();
	await expect(anna.getByText('The settings are saved.')).toBeVisible();
	await anna.getByLabel('Send to').fill('anna@example.org');
	await anna.getByRole('button', { name: 'Send a test e-mail' }).click();
	// Nobody has told this server to trust the certificate of the mailbox.
	await expect(anna.getByText('No encrypted connection with the SMTP server.')).toBeVisible();
	await expect(anna.getByText('UnknownIssuer')).toBeVisible();
	await expectSoundPage(anna);
});

test('a member changes their own password', async () => {
	await anna.getByRole('link', { name: 'My account' }).click();
	const change = async (current: string, password: string) => {
		await anna.getByLabel('Current password').fill(current);
		await anna.getByLabel('New password').fill(password);
		await anna.getByLabel('Confirm the password').fill(password);
		await anna.getByRole('button', { name: 'Change the password' }).click();
	};
	await change('wrong', 'correct horse stable');
	// The form of the number format, above, says nothing.
	await expect(anna.getByRole('alert')).toHaveText(['', 'The current password is wrong.']);
	await expectSoundPage(anna);
	await change(PASSWORD, 'correct horse stable');
	await expect(anna.getByText('The password is changed.')).toBeVisible();
	await change('correct horse stable', PASSWORD);
	await expect(anna.getByLabel('Current password')).toHaveValue('');
	await expect(anna.getByText('The password is changed.')).toBeVisible();
});
