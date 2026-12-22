// Epic 7, story 4 — an agent proposes candidates, every member reads them, and one who works on
// studies accepts or rejects them. The agent is played by requests outside the browser, as curl
// sends them. Anna (administrator) decides; Jade, a read-only member made here, only reads.
// Whatever the test adds to the watchlist, it takes away; its key is revoked at the end.
import {
	expect,
	request,
	test,
	type APIRequestContext,
	type Browser,
	type Page,
	type Request
} from '@playwright/test';
import { mkdirSync } from 'node:fs';
import { choosePassword, expectSoundPage, failOnErrors, PASSWORD, signIn, speak } from './page';

test.describe.configure({ mode: 'serial' });

let anna: Page;
let jade: Page;
let agent: APIRequestContext;
let bearer: string;
let keyId: string;

const PROPOSE = '/api/v1/proposals/candidates';
const MOMENT = /\d\d\.\d\d\.\d{4} \d\d:\d\d/.source;
/** Unlikely on the watchlist of the earlier tests: the test removes them afterwards. */
const ACCEPTED = 'PROPO.US';
const REJECTED = 'NOPRO.US';
const HOSTILE = {
	company_name: '<b>Bold</b> Holding & Co',
	text: '<script>window.pwned = 1</script>\n**not bold** [a link](javascript:alert(1))\n<img src=x onerror="window.pwned = 2">',
	links: ['https://example.org/report?a=1&b=2', 'http://example.com/']
};
const origin = () => ({ origin: process.env.STEADYINVEST_URL! });
const card = (page: Page, symbol: string) => page.locator(`[data-proposal="${symbol}"]`).first();

async function propose(symbol: string, extra: object = {}) {
	const answer = await agent.post(PROPOSE, {
		headers: { authorization: `Bearer ${bearer}` },
		data: { symbol, ...HOSTILE, ...extra }
	});
	return { status: answer.status(), body: await answer.json() };
}

async function open(browser: Browser, name: string, password = PASSWORD): Promise<Page> {
	const page = await (await browser.newContext()).newPage();
	failOnErrors(page);
	await page.goto('/');
	await signIn(page, name, password);
	if (password !== PASSWORD) await choosePassword(page, PASSWORD);
	await expect(page.getByRole('heading', { level: 1 })).toHaveText(
		new RegExp(`^(Welcome|Bienvenue), ${name}$`)
	);
	return page;
}

/** Answer the next question of the page, and give its text. */
async function answerNext(page: Page, yes: boolean): Promise<string> {
	const dialog = await page.waitForEvent('dialog');
	await (yes ? dialog.accept() : dialog.dismiss());
	return dialog.message();
}

async function expectNoSidewaysScroll(page: Page) {
	const [wide, window_] = await page.evaluate(() => [
		document.documentElement.scrollWidth,
		document.documentElement.clientWidth
	]);
	expect(wide).toBeLessThanOrEqual(window_!);
}

test.beforeAll(async ({ browser }) => {
	agent = await request.newContext({ baseURL: process.env.STEADYINVEST_URL });
	anna = await open(browser, 'Anna');
	const reader = await anna.request.post('/app/members', {
		headers: origin(),
		data: { name: 'Jade', access_level: 'read_only' }
	});
	expect(reader.ok()).toBe(true);
	jade = await open(browser, 'Jade', (await reader.json()).temporary_password);
	const { members } = await (await anna.request.get('/app/members')).json();
	const own = members.find((m: { name: string }) => m.name === 'Anna').id;
	const made = await anna.request.post('/app/agent-keys', {
		headers: origin(),
		data: { name: 'Candidates', member: own }
	});
	expect(made.ok()).toBe(true);
	bearer = (await made.json()).value;
	const { keys } = await (await anna.request.get('/app/agent-keys')).json();
	keyId = keys.find((k: { name: string }) => k.name === 'Candidates').id;
});

// The next tests expect Anna's language and her window as they were.
test.afterEach(async () => {
	await anna.locator('header select').selectOption('fr');
	await expect(anna.getByRole('button', { name: 'Se déconnecter' })).toBeVisible();
	await anna.setViewportSize({ width: 1280, height: 720 });
});

test.afterAll(async () => {
	// The watchlist as it was: the accepted symbol leaves it.
	await anna?.request.post('/app/watchlist/remove', {
		headers: origin(),
		data: { ticker: ACCEPTED }
	});
	for (const page of [anna, jade]) await page?.context().close();
	await agent?.dispose();
});

test('E07-REQ-44, 45, 51, 52, 53 — a proposal reads as the agent wrote it, as plain text', async () => {
	expect((await propose(REJECTED)).status).toBe(200);
	const proposed = await propose(ACCEPTED);
	expect([proposed.status, proposed.body.symbol, proposed.body.state]).toEqual([
		200,
		ACCEPTED,
		'open'
	]);
	// No figure beside it: refused, and nothing is stored.
	const priced = await propose('PRICE.US', { price: 12.5 });
	expect([priced.status, priced.body.code, priced.body.params]).toEqual([
		400,
		'invalid_request',
		{ input: 'price' }
	]);

	await anna.locator('header select').selectOption('en');
	await anna.getByRole('navigation').getByRole('link', { name: 'Proposals' }).click();
	await expect(anna.getByRole('heading', { level: 1 })).toHaveText('Proposals');
	await expect(card(anna, 'PRICE.US')).toHaveCount(0);
	const one = card(anna, ACCEPTED);
	await expect(one.locator('[data-state]')).toHaveText('open');
	await expect(one.locator('[data-proposed]')).toHaveText(
		new RegExp(`^Proposed ${MOMENT} by the key Candidates$`)
	);
	const box = one.getByRole('group', { name: "Agent's text" });
	await expect(box).toContainText('Written by the agent and checked by nobody');
	// The text as it was written, markup included, and none of it run or rendered.
	await expect(box.locator('[data-text]')).toHaveText(HOSTILE.text);
	await expect(box.locator('[data-company]')).toHaveText(HOSTILE.company_name);
	await expect(box.locator('b, strong, img, script')).toHaveCount(0);
	expect(await anna.evaluate(() => (window as { pwned?: number }).pwned)).toBeUndefined();
	const links = box.locator('[data-links] a');
	await expect(links).toHaveText(HOSTILE.links);
	for (const [i, link] of HOSTILE.links.entries()) {
		await expect(links.nth(i)).toHaveAttribute('href', link);
		await expect(links.nth(i)).toHaveAttribute('rel', 'noopener noreferrer nofollow');
		await expect(links.nth(i)).toHaveAttribute('target', '_blank');
	}
	await expectSoundPage(anna);
	await expectNoSidewaysScroll(anna);
	// Open, with the buttons, on a phone too.
	const shots = process.env.SCREENSHOT_DIR;
	if (shots) mkdirSync(shots, { recursive: true });
	for (const width of [1280, 390]) {
		await anna.setViewportSize({ width, height: 900 });
		await expectNoSidewaysScroll(anna);
		if (shots) await anna.screenshot({ path: `${shots}/proposals-open-en-${width}.png` });
	}
});

test('E07-REQ-63 — a read-only member reads the proposals and decides nothing', async () => {
	await jade.goto('/proposals');
	await expect(card(jade, ACCEPTED)).toBeVisible();
	await expect(jade.locator('[data-may-not-decide]')).toBeVisible();
	// Button rules: shown grey, with the reason beside; a click asks nothing and sends nothing.
	const accept = jade.getByRole('button', { name: new RegExp(`${ACCEPTED}$`) }).first();
	await expect(accept).toHaveAttribute('aria-disabled', 'true');
	await expect(card(jade, ACCEPTED).locator('[data-reason]').first()).toHaveText(
		/^(Your access is read-only|Votre accès est en lecture seule)$/
	);
	let asked = 0;
	const count = () => (asked += 1);
	jade.on('dialog', count);
	await accept.click({ force: true });
	await expect(card(jade, ACCEPTED).locator('[data-state]')).toHaveText(/^(open|ouverte)$/);
	expect(asked).toBe(0);
	jade.off('dialog', count);
	if (process.env.SCREENSHOT_DIR) {
		await jade.screenshot({ path: `${process.env.SCREENSHOT_DIR}/proposals-read-only-1280.png` });
	}
	await expectSoundPage(jade);
});

test('E07-REQ-56, 60, 61 — a member rejects one, accepts another, and each names its author', async () => {
	await speak(anna, 'en');
	await anna.goto('/proposals');
	const rejected = card(anna, REJECTED);
	// Declined, nothing is sent.
	const question = answerNext(anna, false);
	await anna.getByRole('button', { name: `Reject the proposal ${REJECTED}` }).click();
	expect(await question).toBe(`Reject ${REJECTED}? The decision is final.`);
	await expect(rejected.locator('[data-state]')).toHaveText('open');
	// While the answer is awaited, only the clicked button works; the other waits, with its reason.
	let release = () => {};
	const held = new Promise<void>((r) => (release = r));
	await anna.route('**/rejection', async (route) => {
		await held;
		await route.continue();
	});
	const agreed = answerNext(anna, true);
	await anna.getByRole('button', { name: `Reject the proposal ${REJECTED}` }).click();
	await agreed;
	await expect(rejected.getByRole('button', { name: 'In progress…' })).toBeVisible();
	await expect(rejected.locator('[data-reason]')).toHaveText(['Waiting for the answer of the server']);
	await expect(
		anna.getByRole('button', { name: `Accept the proposal ${REJECTED}` })
	).toHaveAttribute('aria-disabled', 'true');
	release();
	const told = anna.getByRole('status').locator('> p');
	await expect(told).toHaveText(`${REJECTED} is rejected.`);
	await anna.unroute('**/rejection');
	await expect(told).toBeFocused();
	await expect(rejected.locator('[data-state]')).toHaveText('rejected');
	await expect(rejected.locator('[data-decision]')).toHaveText(
		new RegExp(`^Rejected ${MOMENT} by Anna$`)
	);
	await expect(anna.getByRole('button', { name: `Reject the proposal ${REJECTED}` })).toHaveCount(
		0
	);

	// A double click asks once and sends one decision; the question says what it costs.
	let sent = 0;
	const counted = (r: Request) => {
		if (r.method() === 'POST' && r.url().includes('/app/proposals/')) sent += 1;
	};
	anna.on('request', counted);
	const accepted = answerNext(anna, true);
	await anna.getByRole('button', { name: `Accept the proposal ${ACCEPTED}` }).dblclick();
	const asked = await accepted;
	expect(asked).toContain('It goes on the watchlist');
	expect(asked).toContain('up to 13 calls of the daily budget');
	expect(asked).toContain('about 10 calls at each update, for up to 7 updates');
	await expect(told).toHaveText(
		`${ACCEPTED} is accepted and on the watchlist. The next update fetches its data. See the watchlist`
	);
	await expect(card(anna, ACCEPTED).locator('[data-decision]')).toHaveText(
		new RegExp(`^Accepted ${MOMENT} by Anna$`)
	);
	expect(sent).toBe(1);
	anna.off('request', counted);
	// On the watchlist by its symbol alone; no study.
	await told.getByRole('link', { name: 'See the watchlist' }).click();
	await expect(anna.getByRole('rowheader', { name: new RegExp(ACCEPTED) })).toBeVisible();

	// What the agent reads of it.
	const mine = await agent.get('/api/v1/proposals', {
		headers: { authorization: `Bearer ${bearer}` }
	});
	const lines = (await mine.json()).proposals;
	const line = lines.find((l: { symbol: string }) => l.symbol === ACCEPTED);
	expect([line.state, line.decided_by]).toEqual(['accepted', 'Anna']);
});

// E03-REQ-201, 202, 203 — the accepted symbol is on the watchlist before any fetch described it:
// « Create the study » is shown inactive with its reason, and "Update" stays offered. The stand-in
// does not know it, so after 7 updates in a row the reason becomes the day since when EODHD has not
// known it. A read-only member has no such button.
test('E03-REQ-201, 202, 203 — a row never fetched, then unknown to EODHD, offers no study', async () => {
	test.setTimeout(300_000);
	await speak(anna, 'en');
	await anna.goto('/watchlist');
	const row = anna.locator('tbody').filter({ hasText: ACCEPTED });
	const create = row.getByRole('button', { name: `Create the study of ${ACCEPTED}` });
	await expect(create).toHaveAttribute('aria-disabled', 'true');
	await expect(create).toHaveAccessibleDescription(
		"No data yet: update the row or wait for the night's update."
	);
	const update = row.getByRole('button', { name: `Update ${ACCEPTED}` });
	await expect(update).not.toHaveAttribute('aria-disabled');
	// Inactive, a click sends nothing.
	let sent = 0;
	const counted = (r: Request) => {
		if (r.method() === 'POST' && new URL(r.url()).pathname === '/app/studies') sent += 1;
	};
	anna.on('request', counted);
	await create.click({ force: true });
	await anna.waitForTimeout(1000);
	await expect(anna.getByRole('heading', { level: 1 })).toHaveText('Watchlist');
	expect(sent).toBe(0);
	anna.off('request', counted);
	await expectSoundPage(anna);

	await jade.goto('/watchlist');
	await expect(jade.getByRole('rowheader', { name: new RegExp(ACCEPTED) })).toBeVisible();
	await expect(jade.getByRole('button', { name: /^(Create the study|Créer l'étude)/ })).toHaveCount(0);

	// Each update asks for its fundamentals again: room in the day's budget for them. Afterwards
	// the budget as it was, with room left for the lookups of the later tests (review).
	const budget = (daily_calls: number) =>
		anna.request.put('/app/provider/budget', { headers: origin(), data: { daily_calls } });
	const calls = async () => (await (await anna.request.get('/app/provider/runs')).json()) as {
		budget: number;
		calls_today: number;
	};
	const before = (await calls()).budget;
	expect((await budget(2000)).ok()).toBe(true);
	const notFound = row.locator('[data-not-found]');
	try {
		for (let run = 0; run < 8 && (await notFound.count()) === 0; run++) {
			const answered = anna.waitForResponse((r) => r.url().includes('/securities/update'));
			await update.click();
			expect((await answered).status()).toBe(200);
			await expect(update).not.toHaveAttribute('aria-disabled', 'true');
		}
	} finally {
		await budget(Math.max(before, (await calls()).calls_today + 200));
	}
	await expect(notFound).toBeVisible();
	const since = /\d\d\.\d\d\.\d{4}/.exec((await notFound.textContent()) ?? '')?.[0];
	expect(since).toBeTruthy();
	// The reason is read by keyboard: the button keeps the focus and names it.
	await create.focus();
	await expect(create).toBeFocused();
	await expect(create).toHaveAccessibleDescription(
		`EODHD has not known this symbol since ${since}: no study possible.`
	);
	await speak(anna, 'fr');
	await anna.goto('/watchlist');
	await expect(
		row.getByRole('button', { name: `Créer l'étude de ${ACCEPTED}` })
	).toHaveAccessibleDescription(`EODHD ne connaît pas ce symbole depuis le ${since} : pas d'étude possible.`);
	await expectSoundPage(anna);
});

test('a decision taken elsewhere first is named, and a revoked key keeps its proposals', async () => {
	// The page still shows it open; another window decides first: the page says who.
	const again = await propose(ACCEPTED);
	expect(again.status).toBe(200);
	await speak(anna, 'en');
	await anna.goto('/proposals');
	const open = card(anna, ACCEPTED);
	await expect(open.locator('[data-listed]')).toHaveText('Already on the watchlist');
	const done = await anna.request.post(`/app/proposals/${again.body.id}/rejection`, {
		headers: origin()
	});
	expect(done.ok()).toBe(true);
	const question = answerNext(anna, true);
	await anna.getByRole('button', { name: `Accept the proposal ${ACCEPTED}` }).click();
	expect(await question).toContain('already on the watchlist');
	await expect(anna.getByRole('alert')).toHaveText('Anna has already rejected this proposal.');
	await expect(open.locator('[data-decision]')).toHaveText(
		new RegExp(`^Rejected ${MOMENT} by Anna$`)
	);

	const revoked = await anna.request.post(`/app/agent-keys/${keyId}/revocation`, {
		headers: origin()
	});
	expect(revoked.status()).toBe(204);
	await speak(anna, 'en');
	await anna.goto('/proposals');
	await expect(card(anna, REJECTED).locator('[data-proposed]')).toHaveText(
		new RegExp(`^Proposed ${MOMENT} by the key Candidates \\(key revoked since\\)$`)
	);
	const refused = await anna.request.post(`/app/proposals/${again.body.id}/acceptance`, {
		headers: origin()
	});
	expect([refused.status(), (await refused.json()).code]).toEqual([409, 'already_decided']);
});

test('the page and the bar read in both languages at 1280 px and on a phone', async () => {
	const shots = process.env.SCREENSHOT_DIR;
	if (shots) mkdirSync(shots, { recursive: true });
	for (const [language, title, label] of [
		['en', 'Proposals', "Agent's text"],
		['fr', 'Propositions', "Texte de l'agent"]
	] as const) {
		await speak(anna, language);
		await anna.goto('/proposals');
		await expect(anna.getByRole('heading', { level: 1 })).toHaveText(title);
		// Decided, the agent's text is folded: open them all for the picture. The list arrives
		// after the heading: wait for it, as all() does not.
		await expect(anna.getByText(label, { exact: true }).first()).toBeVisible();
		for (const fold of await anna.getByText(label, { exact: true }).all()) {
			if (!(await fold.evaluate((s) => (s.parentElement as HTMLDetailsElement).open))) {
				await fold.click();
			}
		}
		await expect(anna.getByRole('group', { name: label }).first()).toBeVisible();
		for (const width of [1280, 390]) {
			await anna.setViewportSize({ width, height: 900 });
			await expectNoSidewaysScroll(anna);
			await expectSoundPage(anna);
			if (width === 1280) {
				// The bar holds on one line: every shown link and the menu within a few pixels of
				// one height, far less than a second line.
				const tops = await anna
					.getByRole('navigation')
					.locator('a, button')
					.evaluateAll((all) =>
						all
							.map((e) => e.getBoundingClientRect())
							.filter((r) => r.width > 0)
							.map((r) => Math.round(r.top + window.scrollY))
					);
				expect(tops.length).toBeGreaterThanOrEqual(5);
				expect(Math.max(...tops) - Math.min(...tops), `${language}: ${tops}`).toBeLessThan(8);
			}
			if (shots) {
				await anna.screenshot({ path: `${shots}/proposals-${language}-${width}.png`, fullPage: true });
			}
		}
	}
	await expect(anna.getByText('Déjà sur la liste de suivi')).toHaveCount(0);
});
