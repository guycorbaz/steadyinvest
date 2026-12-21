// Epic 7, story 1 — an administrator gives an agent its own key and revokes it. The agent is played
// by requests outside the browser, without cookie nor origin, as curl sends them. Anna reads the
// page in both languages; Hugo works on studies and may not open it.
import {
	expect,
	request,
	test,
	type APIRequestContext,
	type Browser,
	type Page
} from '@playwright/test';
import { writeFileSync } from 'node:fs';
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
let hugo: Page;
let agent: APIRequestContext;
let value: string;

const WHO = '/api/v1/who-am-i';
const MOMENT = /\d\d\.\d\d\.\d{4} \d\d:\d\d/.source;
const key = (name: string) => anna.locator(`[data-key="${name}"]`);

async function ask(bearer?: string) {
	const headers: Record<string, string> = bearer ? { authorization: `Bearer ${bearer}` } : {};
	const answer = await agent.get(WHO, { headers });
	return { status: answer.status(), body: await answer.json() };
}

async function create(browser: Browser, name: string): Promise<Page> {
	await openAdministration(anna, 'Comptes');
	await anna.getByLabel('Nom', { exact: true }).fill(name);
	await anna.getByLabel("Niveau d'accès", { exact: true }).selectOption('studies');
	await anna.getByRole('button', { name: 'Créer le compte' }).click();
	await expect(anna.getByText(`Mot de passe provisoire de ${name}`)).toBeVisible();
	const temporary = await anna.getByRole('status').locator('.font-mono').innerText();
	const page = await (await browser.newContext()).newPage();
	failOnErrors(page);
	await page.goto('/');
	await signIn(page, name, temporary);
	await choosePassword(page, PASSWORD);
	await expect(page.getByRole('heading')).toHaveText(`Welcome, ${name}`);
	return page;
}

/** The page holds in the window: it never scrolls sideways. */
async function expectNoSidewaysScroll(page: Page) {
	const [wide, window_] = await page.evaluate(() => [
		document.documentElement.scrollWidth,
		document.documentElement.clientWidth
	]);
	expect(wide).toBeLessThanOrEqual(window_!);
}

test.beforeAll(async ({ browser }) => {
	agent = await request.newContext({ baseURL: process.env.STEADYINVEST_URL });
	anna = await (await browser.newContext()).newPage();
	failOnErrors(anna);
	await anna.goto('/');
	await signIn(anna, 'Anna', PASSWORD);
	await expect(anna.getByRole('heading')).toHaveText('Bienvenue, Anna');
	hugo = await create(browser, 'Hugo');
});

// The next tests expect Anna's language and her window as they were.
test.afterEach(async () => {
	await anna.locator('header select').selectOption('fr');
	await expect(anna.getByRole('button', { name: 'Se déconnecter' })).toBeVisible();
	await anna.setViewportSize({ width: 1280, height: 720 });
});

test.afterAll(async () => {
	for (const page of [anna, hugo]) await page?.context().close();
	await agent?.dispose();
});

test('E07-REQ-01, 02, 04, 05 — a key is created, shown once, and listed', async () => {
	await anna.getByLabel('Langue').selectOption('en');
	await openAdministration(anna, 'Agent keys');
	await expect(anna.getByRole('heading', { level: 1 })).toHaveText('Agent keys');
	await expect(anna.getByText('There is no key yet.')).toBeVisible();
	const button = anna.getByRole('button', { name: 'Create the key' });
	await expect(button).toHaveAttribute('aria-disabled', 'true');
	await anna.getByLabel('Name of the key').fill('Claude laptop');
	await anna.getByLabel('Member', { exact: true }).selectOption({ label: 'Hugo (studies)' });
	await button.click();
	const shown = anna.locator('[data-key-value]');
	await expect(shown).toHaveText(/^steadyinvest_[0-9a-f]{32}_[0-9a-f]{64}$/);
	await expect(anna.getByText('It will not be shown again.')).toBeVisible();
	value = await shown.innerText();
	// `docker/test-image.sh` looks for it in the log of the server.
	if (process.env.AGENT_KEY_FILE) writeFileSync(process.env.AGENT_KEY_FILE, value);
	await expectSoundPage(anna);
	await expectNoSidewaysScroll(anna);

	const line = key('Claude laptop');
	await expect(line).toContainText('active');
	await expect(line).toContainText('Hugo (studies)');
	await expect(line).toContainText(new RegExp(`${MOMENT}, by Anna`));
	await expect(line).toContainText('never');

	// The same name, whatever its case.
	await anna.getByLabel('Name of the key').fill('claude LAPTOP');
	await anna.getByLabel('Member', { exact: true }).selectOption({ label: 'Hugo (studies)' });
	await button.click();
	await expect(anna.getByText('A key already has this name, active or revoked.')).toBeVisible();

	await anna.reload();
	await expect(line).toBeVisible();
	await expect(shown).toHaveCount(0);
	expect(await anna.content()).not.toContain(value);
});

test('E07-REQ-06, 07, 17, 18 — the agent is served, then refused, and each request is shown', async () => {
	const me = await ask(value);
	expect(me.status).toBe(200);
	expect(me.body).toEqual({
		key: 'Claude laptop',
		member: 'Hugo',
		access_level: 'studies',
		functions: ['who_am_i']
	});
	expect((await ask()).body.code).toBe('not_signed_in');
	// A session is no key, and a key no session.
	expect((await anna.request.get(WHO)).status()).toBe(401);
	const web = await agent.get('/app/studies', { headers: { authorization: `Bearer ${value}` } });
	expect((await web.json()).code).toBe('not_signed_in');

	await anna.getByLabel('Langue').selectOption('en');
	await anna.goto('/agent-keys');
	const line = key('Claude laptop');
	await expect(line).toContainText(new RegExp(`Last use ${MOMENT}`));
	anna.once('dialog', (d) => d.dismiss());
	await anna.getByRole('button', { name: 'Revoke the key Claude laptop' }).click();
	await expect(line.locator('[data-state]')).toHaveText('active');
	expect((await ask(value)).status).toBe(200);
	anna.once('dialog', (d) => d.accept());
	await anna.getByRole('button', { name: 'Revoke the key Claude laptop' }).click();
	const told = anna.getByRole('status').locator('> div');
	await expect(told).toHaveText('The key Claude laptop is revoked.');
	await expect(told).toBeFocused();
	const refused = await ask(value);
	expect([refused.status, refused.body.code]).toEqual([401, 'key_revoked']);

	await anna.reload();
	await expect(line.locator('[data-state]')).toHaveText('revoked');
	await expect(line).toContainText(new RegExp(`Revoked ${MOMENT}, by Anna`));
	await expect(anna.getByRole('button', { name: 'Revoke the key Claude laptop' })).toHaveCount(0);
	await line.getByText('Last 50 requests').click();
	const requests = line.locator('[data-request]');
	await expect(requests).toHaveCount(3);
	await expect(requests.nth(0)).toContainText('refused (401): key_revoked');
	await expect(requests.nth(1)).toContainText('served (200)');
	await expect(requests.nth(1)).toContainText('who_am_i');
	const unknown = anna.locator('[data-unknown]');
	await unknown.getByText('Last 50 requests').click();
	await expect(unknown.locator('[data-request]').first()).toContainText(
		'refused (401): not_signed_in'
	);
	await expectSoundPage(anna);
});

test('the page reads in both languages at 1280 px and on a phone', async () => {
	for (const [language, title, open] of [
		['en', 'Agent keys', 'Last 50 requests'],
		['fr', 'Clés des agents', '50 dernières demandes']
	] as const) {
		await anna.locator('header select').selectOption(language);
		await anna.goto('/agent-keys');
		await expect(anna.getByRole('heading', { level: 1 })).toHaveText(title);
		for (const text of await anna.getByText(open).all()) await text.click();
		await expect(anna.locator('[data-request]').first()).toBeVisible();
		for (const width of [1280, 390]) {
			await anna.setViewportSize({ width, height: 844 });
			await expectNoSidewaysScroll(anna);
			await expectSoundPage(anna);
		}
	}
	// On the phone, in French: a second key, and its value holds in the page.
	await anna.getByLabel('Nom de la clé').fill('Script du soir');
	await anna.getByLabel('Membre', { exact: true }).selectOption({ label: 'Hugo (études)' });
	await anna.getByRole('button', { name: 'Créer la clé' }).click();
	await expect(anna.locator('[data-key-value]')).toBeVisible();
	await expect(anna.getByText('Elle ne sera plus affichée.')).toBeVisible();
	await expectNoSidewaysScroll(anna);
	await expect(key('Script du soir')).toContainText('jamais');
});

test('E07-REQ-21 — a member below the administrator level sees no link and is refused', async () => {
	await expect(hugo.getByRole('button', { name: 'Administration' })).toHaveCount(0);
	await hugo.goto('/agent-keys');
	await expect(hugo.getByRole('alert')).toHaveText('Your access level does not allow this.');
	await expect(hugo.getByRole('button')).toHaveText(['Sign out']);
});
