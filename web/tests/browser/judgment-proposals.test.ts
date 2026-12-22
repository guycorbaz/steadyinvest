// Epic 7, story 5 — an agent proposes judgment values; the study shows them beside the judgment and
// the Proposals page with their study; the member who holds the edit hand accepts one as their own
// entry, and any member who works on studies rejects one without the lock. The agent is played by
// requests outside the browser, as curl sends them. Anna decides; a study made here holds the
// values; the key is revoked at the end, and no proposal stays open.
import { expect, request, test, type APIRequestContext, type Page } from '@playwright/test';
import { mkdirSync } from 'node:fs';
import { expectSoundPage, failOnErrors, PASSWORD, signIn } from './page';

test.describe.configure({ mode: 'serial' });

let anna: Page;
let agent: APIRequestContext;
let bearer: string;
let keyId: string;
let study: string;
/** Anna's number format before the test, saved again after it. */
let formatBefore = '';

/** Anna's number format, saved from "Mon compte"; the format it replaces. */
async function saveFormat(page: Page, chosen: string): Promise<string> {
	await page.getByRole('link', { name: 'Mon compte' }).click();
	const select = page.getByLabel('Format des nombres');
	const before = await select.inputValue();
	await select.selectOption(chosen);
	await page.getByRole('button', { name: 'Enregistrer le format des nombres' }).click();
	await expect(page.getByText('Les nombres suivent désormais ce format.')).toBeVisible();
	return before;
}

const SYMBOL = 'JUDGE.SW';
const KEY = 'Judgments';
const MOMENT = /\d\d\.\d\d\.\d{4} \d\d:\d\d/.source;
const TEXT = '<script>window.pwned = 1</script>\nTen years of P/E between 10 and 14. **not bold**';
const origin = () => ({ origin: process.env.STEADYINVEST_URL! });
const shots = () => {
	const dir = process.env.SCREENSHOT_DIR;
	if (dir) mkdirSync(dir, { recursive: true });
	return dir;
};

async function revision(): Promise<number> {
	const read = await agent.get(`/api/v1/studies/${study}`, {
		headers: { authorization: `Bearer ${bearer}` }
	});
	return (await read.json()).last_change.revision;
}

async function propose(field: string, value: string, version?: number) {
	const answer = await agent.post('/api/v1/proposals/judgments', {
		headers: { authorization: `Bearer ${bearer}` },
		data: {
			study,
			study_version: version ?? (await revision()),
			field,
			value,
			text: TEXT,
			links: ['https://example.org/pe-history']
		}
	});
	return { status: answer.status(), body: await answer.json() };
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

const mark = (page: Page, field: string) => page.locator(`[data-judgment-proposal="${field}"]`);

test.beforeAll(async ({ browser }) => {
	agent = await request.newContext({ baseURL: process.env.STEADYINVEST_URL });
	anna = await (await browser.newContext()).newPage();
	failOnErrors(anna);
	await anna.goto('/');
	await signIn(anna, 'Anna', PASSWORD);
	await expect(anna.getByRole('heading', { level: 1 })).toHaveText(/^(Welcome|Bienvenue), Anna$/);
	// An earlier test may have chosen another number format: the texts below use 1'234.56.
	await anna.locator('header select').selectOption('fr');
	formatBefore = await saveFormat(anna, 'apostrophe');
	const created = await anna.request.post('/app/studies', {
		headers: origin(),
		data: { ticker: SYMBOL, empty: true, currency: 'CHF' }
	});
	expect(created.ok()).toBe(true);
	study = (await created.json()).id;
	const { members } = await (await anna.request.get('/app/members')).json();
	const own = members.find((m: { name: string }) => m.name === 'Anna').id;
	const made = await anna.request.post('/app/agent-keys', {
		headers: origin(),
		data: { name: KEY, member: own }
	});
	expect(made.ok()).toBe(true);
	bearer = (await made.json()).value;
	const { keys } = await (await anna.request.get('/app/agent-keys')).json();
	keyId = keys.find((k: { name: string }) => k.name === KEY).id;
});

// The next tests expect Anna's language and her window as they were, and no editing.
test.afterEach(async () => {
	const finish = anna.getByRole('button', {
		name: /^(Finish editing|Terminer la modification)$/
	});
	if (await finish.isVisible()) await finish.click();
	await anna.locator('header select').selectOption('fr');
	await expect(anna.getByRole('button', { name: 'Se déconnecter' })).toBeVisible();
	await anna.setViewportSize({ width: 1280, height: 720 });
});

test.afterAll(async () => {
	// No proposal stays open, and the key goes.
	const page = await anna?.request.get('/app/proposals');
	for (const p of (await page?.json())?.proposals ?? []) {
		if (p.kind === 'judgment' && !p.decision) {
			await anna.request.post(`/app/proposals/${p.id}/rejection`, {
				headers: origin()
			});
		}
	}
	if (keyId) {
		await anna?.request.post(`/app/agent-keys/${keyId}/revocation`, {
			headers: origin()
		});
	}
	if (anna && formatBefore !== '') {
		await anna.locator('header select').selectOption('fr');
		await saveFormat(anna, formatBefore);
	}
	await anna?.context().close();
	await agent?.dispose();
});

test('E07-REQ-65, 66, 70 — a proposal stands under its judgment, its text as plain text', async () => {
	const proposed = await propose('judged_avg_high_pe', '12');
	expect([proposed.status, proposed.body.state, proposed.body.value]).toEqual([200, 'open', '12']);
	expect((await propose('judged_avg_low_pe', '8')).status).toBe(200);
	const refused = await propose('rationale', '12');
	expect([refused.status, refused.body.code, refused.body.params]).toEqual([
		400,
		'invalid_request',
		{ input: 'field' }
	]);

	await anna.locator('header select').selectOption('en');
	await anna.goto(`/studies/${study}`);
	const high = mark(anna, 'judged_avg_high_pe');
	await expect(high.locator('summary')).toHaveText(`Agent's proposal: 12 (key ${KEY})`);
	await high.locator('summary').click();
	await expect(high.locator('[data-value-now]')).toHaveText('Value in use: —');
	await expect(high.locator('[data-changed]')).toHaveCount(0);
	const box = high.getByRole('group', {
		name: "Agent's text on Average high P/E"
	});
	await expect(box).toContainText('Written by the agent and checked by nobody');
	await expect(box.locator('[data-text]')).toHaveText(TEXT);
	await expect(box.locator('b, strong, script')).toHaveCount(0);
	expect(await anna.evaluate(() => (window as { pwned?: number }).pwned)).toBeUndefined();
	const link = box.locator('[data-links] a');
	await expect(link).toHaveAttribute('rel', 'noopener noreferrer nofollow');
	await expect(link).toHaveAttribute('target', '_blank');
	// Button rules: without Edit, Accept is grey with its reason; Reject needs no lock.
	const accept = high.getByRole('button', {
		name: 'Accept 12 for Average high P/E'
	});
	await expect(accept).toHaveAttribute('aria-disabled', 'true');
	await expect(high.locator('[data-reason]')).toHaveText(['Choose Edit first']);
	await expect(
		high.getByRole('button', { name: 'Reject 12 for Average high P/E' })
	).not.toHaveAttribute('aria-disabled', 'true');
	await expectSoundPage(anna);
	const dir = shots();
	for (const width of [1280, 390]) {
		await anna.setViewportSize({ width, height: 900 });
		await expectNoSidewaysScroll(anna);
		// On a phone the proposal is for reading.
		await expect(accept).toBeVisible({ visible: width > 640 });
		await high.scrollIntoViewIfNeeded();
		if (dir)
			await anna.screenshot({
				path: `${dir}/judgment-proposal-study-en-${width}.png`
			});
	}
});

test('E07-REQ-72, 73 — the member who holds the edit hand accepts: their entry, proposed by the agent', async () => {
	await anna.locator('header select').selectOption('en');
	await anna.goto(`/studies/${study}`);
	await anna.getByRole('button', { name: 'Edit', exact: true }).click();
	await expect(anna.getByRole('button', { name: 'Finish editing' })).toBeVisible();
	const high = mark(anna, 'judged_avg_high_pe');
	await high.locator('summary').click();
	const question = answerNext(anna, true);
	await high.getByRole('button', { name: 'Accept 12 for Average high P/E' }).click();
	expect(await question).toBe(
		`Use 12 for Average high P/E? It becomes your entry, shown in the history as proposed by the agent ${KEY}.`
	);
	// Said near the panel, and the focus goes to the judgment's field: its button is gone.
	await expect(anna.locator('[data-judgments] [data-proposal-said]')).toHaveText(
		'12 is saved for Average high P/E as your entry.'
	);
	await expect(high).toHaveCount(0);
	await expect(anna.locator('#j-judged_avg_high_pe')).toHaveValue('12');
	await expect(anna.locator('#j-judged_avg_high_pe')).toBeFocused();
	await anna.getByRole('button', { name: 'History', exact: true }).click();
	await expect(
		anna.getByRole('cell', {
			name: `Judgment: Average high P/E, proposed by agent ${KEY}`
		})
	).toBeVisible();
});

test('E07-REQ-69, 75 — the Proposals page shows the study and the values; a member rejects there', async () => {
	await anna.locator('header select').selectOption('en');
	await anna.goto('/proposals');
	const card = anna.locator('[data-judgment-proposal="judged_avg_low_pe"]').first();
	await expect(card.locator('h2')).toHaveText(`${SYMBOL} · Average low P/E`);
	await expect(card.locator('[data-state]')).toHaveText('open');
	await expect(card.locator('[data-values]')).toHaveText('Value in use: none · Proposed value: 8');
	await expect(card.getByRole('link', { name: 'Open the study' })).toHaveAttribute(
		'href',
		`/studies/${study}`
	);
	await expect(card).toContainText(
		'Accepting happens in the study, by the member who holds the edit hand.'
	);
	const accepted = anna.locator('[data-judgment-proposal="judged_avg_high_pe"]').first();
	await expect(accepted.locator('[data-decision]')).toHaveText(
		new RegExp(`^Accepted ${MOMENT} by Anna, in revision \\d+$`)
	);
	await expectSoundPage(anna);
	const question = answerNext(anna, true);
	await card
		.getByRole('button', {
			name: `Reject the value proposed for Average low P/E of ${SYMBOL}`
		})
		.click();
	expect(await question).toBe(
		`Reject the value 8 proposed for Average low P/E of ${SYMBOL}? The decision is final, and the study does not change.`
	);
	const told = anna.getByRole('status').locator('> p');
	await expect(told).toHaveText(`The value proposed for Average low P/E of ${SYMBOL} is rejected.`);
	await expect(told).toBeFocused();
	await expect(card.locator('[data-decision]')).toHaveText(
		new RegExp(`^Rejected ${MOMENT} by Anna$`)
	);
});

test('E07-REQ-72 — a value changed since the proposal is shown beside it, in French, on a phone too', async () => {
	// The agent read the revision before the accepted value.
	const before = (await revision()) - 1;
	expect((await propose('judged_avg_high_pe', '13.5', before)).status).toBe(200);
	await anna.goto(`/studies/${study}`);
	const high = mark(anna, 'judged_avg_high_pe');
	await expect(high.locator('summary')).toHaveText(`Proposition d'un agent : 13.5 (clé ${KEY})`);
	await high.locator('summary').click();
	await expect(high.locator('[data-value-now]')).toHaveText('Valeur en usage : 12');
	await expect(high.locator('[data-changed]')).toHaveText(
		`La valeur a changé depuis la proposition : elle n'avait pas de valeur à la révision ${before}.`
	);
	await expectSoundPage(anna);
	const dir = shots();
	for (const width of [1280, 390]) {
		await anna.setViewportSize({ width, height: 900 });
		await expectNoSidewaysScroll(anna);
		await high.scrollIntoViewIfNeeded();
		if (dir)
			await anna.screenshot({
				path: `${dir}/judgment-proposal-study-fr-${width}.png`
			});
	}
	await anna.setViewportSize({ width: 1280, height: 900 });
	await anna.goto('/proposals');
	const card = anna.locator('[data-judgment-proposal="judged_avg_high_pe"]').first();
	await expect(card.locator('[data-changed]')).toHaveText(
		`À la proposition, l'étude était à la révision ${before} et le jugement n'avait pas de valeur.`
	);
	for (const width of [1280, 390]) {
		await anna.setViewportSize({ width, height: 900 });
		await expectNoSidewaysScroll(anna);
		await expectSoundPage(anna);
		if (dir)
			await anna.screenshot({
				path: `${dir}/judgment-proposals-fr-${width}.png`,
				fullPage: true
			});
	}
	// Rejected from the study, without Edit.
	await anna.setViewportSize({ width: 1280, height: 900 });
	await anna.goto(`/studies/${study}`);
	await high.locator('summary').click();
	const question = answerNext(anna, true);
	await high.getByRole('button', { name: 'Refuser 13.5 pour C/B moyen haut' }).click();
	expect(await question).toContain('La décision est définitive');
	await expect(high).toHaveCount(0);
	// Without Edit the judgment has no field: the sentence that says it takes the focus.
	const said = anna.locator('[data-judgments] [data-proposal-said]');
	await expect(said).toHaveText('La valeur 13.5 proposée pour C/B moyen haut est refusée.');
	await expect(said).toBeFocused();
});

test('after a decision, a field that the screen hides leaves the focus to the sentence', async () => {
	expect((await propose('judged_avg_low_pe', '9')).status).toBe(200);
	await anna.locator('header select').selectOption('en');
	await anna.goto(`/studies/${study}`);
	await anna.getByRole('button', { name: 'Edit', exact: true }).click();
	await expect(anna.getByRole('button', { name: 'Finish editing' })).toBeVisible();
	const low = mark(anna, 'judged_avg_low_pe');
	await low.locator('summary').click();
	// Hidden on a narrow screen, it is still in the page.
	const accept = low.getByRole('button', {
		name: 'Accept 9 for Average low P/E',
		includeHidden: true
	});
	await expect(accept).toBeVisible();
	// The window narrows before the answer: the judgment's field is hidden there.
	await anna.setViewportSize({ width: 390, height: 900 });
	const question = answerNext(anna, true);
	await accept.dispatchEvent('click');
	await question;
	const said = anna.locator('[data-judgments] [data-proposal-said]');
	await expect(said).toHaveText('9 is saved for Average low P/E as your entry.');
	await expect(anna.locator('#j-judged_avg_low_pe')).toBeHidden();
	await expect(said).toBeFocused();
	await anna.setViewportSize({ width: 1280, height: 900 });
	await expect(anna.locator('#j-judged_avg_low_pe')).toHaveValue('9');
});
