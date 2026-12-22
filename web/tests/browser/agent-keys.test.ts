// Epic 7, story 1 — an administrator gives an agent its own key and revokes it. The agent is played
// by requests outside the browser, without cookie nor origin, as curl sends them. Anna reads the
// page in both languages; Hugo works on studies and may not open it.
import {
	expect,
	request,
	test,
	type APIRequestContext,
	type Browser,
	type Page,
	type Request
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

/** Answer the next question of the page, and give its text. */
async function answerNext(yes: boolean): Promise<string> {
	const dialog = await anna.waitForEvent('dialog');
	await (yes ? dialog.accept() : dialog.dismiss());
	return dialog.message();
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
	const title = anna.getByRole('heading', { name: 'New key: Claude laptop' });
	await expect(shown).toHaveText(/^steadyinvest_[0-9a-f]{32}_[0-9a-f]{64}$/);
	await expect(anna.getByText('It will not be shown again.')).toBeVisible();
	// The focus says that the key is there; no region reads its characters aloud.
	await expect(title).toBeFocused();
	await expect(anna.locator('[role=status] [data-key-value], [role=alert] [data-key-value]')).toHaveCount(0);
	await expect(anna.locator('[data-clear]')).toContainText('This connection is not encrypted.');
	await expect(anna.getByText('Times are in the time zone of this browser: ')).toBeVisible();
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

	// Another key would take the place of the value: the page asks first. Declined, nothing is sent,
	// and what was typed stays.
	const name = anna.getByLabel('Name of the key');
	const member = anna.getByLabel('Member', { exact: true });
	let sent = 0;
	const count = (r: Request) => {
		if (r.method() === 'POST' && r.url().endsWith('/app/agent-keys')) sent += 1;
	};
	anna.on('request', count);
	await name.fill('claude LAPTOP');
	await member.selectOption({ label: 'Hugo (studies)' });
	const question = answerNext(false);
	await button.click();
	expect(await question).toBe(
		'The key Claude laptop is still shown and cannot be shown again. Leave without it?'
	);
	await expect(name).toHaveValue('claude LAPTOP');
	await expect(member.locator('option:checked')).toHaveText('Hugo (studies)');
	await expect(shown).toHaveText(value);
	expect(sent).toBe(0);
	// Accepted: the same name, whatever its case, is refused, and a refusal takes nothing away.
	const accepted = answerNext(true);
	await button.click();
	await accepted;
	await expect(anna.getByText('A key already has this name, active or revoked.')).toBeVisible();
	await expect(shown).toHaveText(value);
	expect(sent).toBe(1);
	anna.off('request', count);

	// Leaving asks first, by a link, by signing out and by a reload.
	const stay = async (leave: () => Promise<unknown>, type: string) => {
		const asked = anna.waitForEvent('dialog');
		const left = leave().catch(() => null); // a reload that is given up ends with an error
		const dialog = await asked;
		expect(dialog.type()).toBe(type);
		await dialog.dismiss();
		if (type === 'confirm') await left;
		await expect(shown).toHaveText(value);
	};
	await stay(() => anna.getByRole('link', { name: 'Studies' }).click(), 'confirm');
	await stay(() => anna.getByRole('button', { name: 'Sign out' }).click(), 'confirm');
	await stay(() => anna.evaluate(() => location.reload()), 'beforeunload');

	await anna.getByRole('button', { name: 'I have copied the key' }).click();
	await expect(shown).toHaveCount(0);
	// Nothing is shown any more: nothing asks (an unexpected dialog would cancel the reload).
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
		functions: [
			'who_am_i',
			'list_studies',
			'read_study',
			'read_notes',
			'read_method_rules',
			'propose_candidate',
			'propose_judgment',
			'list_my_proposals'
		]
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
	const told = anna.getByRole('status').locator('> p');
	await expect(told).toHaveText('The key Claude laptop is revoked.');
	await expect(told).toBeFocused();
	const refused = await ask(value);
	expect([refused.status, refused.body.code]).toEqual([401, 'key_revoked']);

	await anna.reload();
	await expect(line.locator('[data-state]')).toHaveText('revoked');
	await expect(line).toContainText(new RegExp(`Revoked ${MOMENT}, by Anna`));
	await expect(anna.getByRole('button', { name: 'Revoke the key Claude laptop' })).toHaveCount(0);
	await line.getByText('Up to 50 latest requests').click();
	const requests = line.locator('[data-request]');
	await expect(requests).toHaveCount(3);
	await expect(requests.nth(0)).toContainText('Refused: the key is revoked 401 key_revoked');
	await expect(requests.nth(1)).toContainText('Served 200');
	await expect(requests.nth(1)).toContainText('Who am I who_am_i');
	const unknown = anna.locator('[data-unknown]');
	await unknown.getByText('Up to 50 latest requests').click();
	await expect(unknown.locator('[data-request]').first()).toContainText(
		'Refused: no known key 401 not_signed_in'
	);
	await expectSoundPage(anna);
});

test('the page reads in both languages at 1280 px and on a phone', async () => {
	for (const [language, title, open] of [
		['en', 'Agent keys', 'Up to 50 latest requests'],
		['fr', 'Clés des agents', "Jusqu'à 50 dernières demandes"]
	] as const) {
		await anna.locator('header select').selectOption(language);
		await anna.goto('/agent-keys');
		await expect(anna.getByRole('heading', { level: 1 })).toHaveText(title);
		// The list arrives after the heading: wait for it, as all() does not.
		await expect(anna.getByText(open).first()).toBeVisible();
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

test('a double click makes one key, and a lost answer leaves a key to revoke', async () => {
	await anna.locator('header select').selectOption('en');
	const make = async (name: string) => {
		await anna.getByLabel('Name of the key').fill(name);
		await anna.getByLabel('Member', { exact: true }).selectOption({ label: 'Hugo (studies)' });
	};
	const button = anna.getByRole('button', { name: 'Create the key' });
	let sent = 0;
	anna.on('request', (r) => {
		if (r.method() === 'POST' && r.url().endsWith('/app/agent-keys')) sent += 1;
	});
	// The key of the test before is still shown: once agreed, the next one takes its place. The
	// question holds the first click back, so the page is asked by the first click alone.
	const shown = anna.locator('[data-key-value]');
	const before = await shown.innerText();
	await make('Double');
	const replaced = answerNext(true);
	await button.dblclick();
	expect(await replaced).toContain('The key Script du soir is still shown');
	await expect(anna.getByRole('heading', { name: 'New key: Double' })).toBeVisible();
	await expect(shown).toHaveCount(1);
	await expect(shown).not.toHaveText(before);
	expect(sent).toBe(1);

	// The server makes the key, and its answer is lost on the way.
	await anna.route('**/app/agent-keys', async (route) => {
		if (route.request().method() !== 'POST') return route.continue();
		await route.fetch();
		await route.abort();
	});
	await make('Lost  answer');
	const agreed = answerNext(true);
	await button.click();
	await agreed;
	await expect(anna.getByText('The server does not answer.')).toBeVisible();
	await expect(anna.getByText('The key Lost answer is in the list, but')).toBeVisible();
	await expect(key('Lost answer').locator('[data-state]')).toHaveText('active');
	await expect(anna.getByRole('heading', { name: 'New key: Double' })).toBeVisible();
	await anna.unroute('**/app/agent-keys');
});

test('a key revoked elsewhere is refused and shown revoked, and the new key stays', async () => {
	await anna.locator('header select').selectOption('en');
	const { keys } = await (await anna.request.get('/app/agent-keys')).json();
	const id = keys.find((k: { name: string }) => k.name === 'Lost answer').id;
	const origin = process.env.STEADYINVEST_URL!;
	const elsewhere = await anna.request.post(`/app/agent-keys/${id}/revocation`, {
		headers: { origin }
	});
	expect(elsewhere.status()).toBe(204);
	anna.once('dialog', (d) => d.accept());
	await anna.getByRole('button', { name: 'Revoke the key Lost answer' }).click();
	await expect(
		anna.getByText('This key is no longer active: it was already revoked.')
	).toBeVisible();
	await expect(key('Lost answer').locator('[data-state]')).toHaveText('revoked');
	await expect(anna.getByRole('heading', { name: 'New key: Double' })).toBeVisible();
	await anna.getByRole('button', { name: 'I have copied the key' }).click();
});

test('E07-REQ-10 — an active key says that its member is closed or has a temporary password', async () => {
	const { members } = await (await anna.request.get('/app/members')).json();
	const headers = { origin: process.env.STEADYINVEST_URL! };
	const post = async (path: string, data: object) => {
		const answer = await anna.request.post(`/app/${path}`, { headers, data });
		expect(answer.ok(), path).toBe(true);
		return answer;
	};
	expect(members.some((m: { name: string }) => m.name === 'Irma')).toBe(false);
	await post('members', { name: 'Irma', access_level: 'read_only' });
	const listed = await (await anna.request.get('/app/members')).json();
	const irma = listed.members.find((m: { name: string }) => m.name === 'Irma').id;
	const made = await (await post('agent-keys', { name: 'Key of Irma', member: irma })).json();
	await anna.locator('header select').selectOption('fr');
	await anna.goto('/agent-keys');
	const line = key('Key of Irma');
	await expect(line).toContainText('Ce membre a un mot de passe provisoire');
	expect((await ask(made.value)).body.code).toBe('password_change_needed');
	await post(`members/${irma}/close`, {});
	await anna.reload();
	await expect(line).toContainText('Le compte de ce membre est fermé');
	await expect(line.locator('[data-state]')).toHaveText('active');
	const refused = await ask(made.value);
	expect([refused.status, refused.body.code]).toEqual([403, 'member_closed']);
});

test('E07-REQ-21 — a member below the administrator level sees no link and is refused', async () => {
	await expect(hugo.getByRole('button', { name: 'Administration' })).toHaveCount(0);
	await hugo.goto('/agent-keys');
	await expect(hugo.getByRole('alert')).toHaveText('Your access level does not allow this.');
	await expect(hugo.getByRole('button')).toHaveText(['Sign out']);
});
