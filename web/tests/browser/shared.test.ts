// Two members share the study that `studies.test.ts` created, one editor at a time (E03-REQ-52 to
// 66). Anna (administrator, French) creates Gina (studies) and Iris (read-only), each in a browser
// of their own. The end of a lock after 15 minutes without input is decided by the server's clock
// and tested in `crates/services/tests/lock.rs`; here, the page's warning and its end message are
// shown from answers of the server that the test changes on their way.
import { expect, test, type Browser, type Page } from '@playwright/test';
import { choosePassword, expectSoundPage, failOnErrors, PASSWORD, signIn } from './page';

test.describe.configure({ mode: 'serial', timeout: 60_000 });

let anna: Page;
let gina: Page;
let iris: Page;
let study: string;

/** The lock state that a page asks for (E03-REQ-64). */
const LOCK_STATE = /\/app\/studies\/[^/]+\/lock(\?.*)?$/;
const time = /\d\d:\d\d/.source;

async function create(browser: Browser, name: string, level: string): Promise<Page> {
	await anna.goto('/accounts');
	await anna.getByLabel('Nom', { exact: true }).fill(name);
	await anna.getByLabel("Niveau d'accès", { exact: true }).selectOption(level);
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

test.beforeAll(async ({ browser }) => {
	anna = await (await browser.newContext()).newPage();
	failOnErrors(anna);
	await anna.goto('/');
	await signIn(anna, 'Anna', PASSWORD);
	await expect(anna.getByRole('heading')).toHaveText('Bienvenue, Anna');
	gina = await create(browser, 'Gina', 'studies');
	iris = await create(browser, 'Iris', 'read_only');
	await anna.getByRole('navigation').getByRole('link', { name: 'Études' }).click();
	await anna.getByRole('link', { name: 'Example Foods SA' }).click();
	await expect(anna.getByRole('heading', { level: 1 })).toHaveText('Example Foods SA');
	study = new URL(anna.url()).pathname;
});

test.afterAll(async () => {
	for (const page of [anna, gina, iris]) await page?.context().close();
});

const judgments = (page: Page, name: string) => page.getByRole('region', { name });

test('the others see who edits, and Edit is disabled with the reason', async () => {
	await anna.getByRole('button', { name: 'Modifier', exact: true }).click();
	await expect(anna.getByRole('button', { name: 'Terminer la modification' })).toBeVisible();

	// E03-REQ-52, 53 — a studies member: the band of their level, "Edit" disabled with the reason.
	await gina.goto(study);
	const band = new RegExp(
		`^Anna has been editing this study since ${time}\\. You can read it and add a note\\.$`
	);
	await expect(gina.getByText(band)).toBeVisible();
	const edit = gina.getByRole('button', { name: 'Edit', exact: true });
	await expect(edit).toBeDisabled();
	// E04-REQ-111 — the short reason beside the button, then the band that says more. The owner's
	// trial of 0.1.0-rc.2 asks for a reason beside every inactive button, over "said once" (UX
	// review 2026-12-18, item 7).
	await expect(edit).toHaveAttribute('aria-disabled', 'true');
	await expect(gina.getByText('Anna is editing this study', { exact: true })).toBeVisible();
	const reasonThenBand = new RegExp(`^Anna is editing this study ${band.source.slice(1)}`);
	await expect(edit).toHaveAccessibleDescription(reasonThenBand);
	await expect(gina.getByText('Anna is editing this study.')).toHaveCount(0);
	await expectSoundPage(gina);

	// A read-only member: the band of their level, and nothing to edit.
	await iris.goto(study);
	const readOnly = new RegExp(`^Anna has been editing this study since ${time}\\. You can read it\\.$`);
	await expect(iris.getByText(readOnly)).toBeVisible();
	await expect(iris.getByRole('button', { name: 'Edit', exact: true })).toHaveCount(0);
});

test('a reader is told of a newer version, and the values shown do not move', async () => {
	// E03-REQ-66 — Gina reads with the focus on a button; Anna saves a judgment.
	const kept = judgments(gina, 'Judgments');
	await expect(kept.getByText('18.5', { exact: true })).toBeVisible();
	const details = gina.getByRole('button', { name: 'Details of Average high P/E' });
	await details.focus();
	const highPe = anna.getByLabel('C/B moyen haut', { exact: true });
	await highPe.fill('19,5');
	const saved = anna.waitForResponse((r) => r.url().endsWith('/entries'));
	await anna.keyboard.press('Enter');
	expect((await saved).status()).toBe(200);

	await expect(gina.getByText('Anna saved changes.')).toBeVisible({ timeout: 8000 });
	await expect(kept.getByText('18.5', { exact: true })).toBeVisible();
	await expect(details).toBeFocused();
	await gina.getByRole('button', { name: 'Show them' }).click();
	await expect(kept.getByText('19.5', { exact: true })).toBeVisible();
	await expect(gina.getByText('Anna saved changes.')).toHaveCount(0);
});

test('a visible page asks every 5 seconds, and a hidden one does not ask', async () => {
	// E03-REQ-64, 65 — the requests of Iris's page, counted.
	let asked = 0;
	iris.on('request', (r) => {
		if (r.method() === 'GET' && LOCK_STATE.test(r.url())) asked += 1;
	});
	const visibility = (state: 'visible' | 'hidden') =>
		iris.evaluate((state) => {
			Object.defineProperty(document, 'visibilityState', { value: state, configurable: true });
			document.dispatchEvent(new Event('visibilitychange'));
		}, state);
	await iris.waitForTimeout(11_000);
	expect(asked).toBeGreaterThanOrEqual(2);
	expect(asked).toBeLessThanOrEqual(3);
	await visibility('hidden');
	asked = 0;
	await iris.waitForTimeout(11_000);
	expect(asked).toBe(0);
	// Shown again: it asks at once, then every 5 seconds.
	await visibility('visible');
	await expect.poll(() => asked).toBe(1);
	await iris.waitForTimeout(5_500);
	expect(asked).toBe(2);
});

test('a second tab moves the lock, and the first one says so and keeps its field', async () => {
	// A value typed in the first tab, not confirmed.
	const lowPe = anna.getByLabel('C/B moyen bas', { exact: true });
	await lowPe.fill('77');

	// E03-REQ-60 — the same member opens the study in a second tab.
	const second = await anna.context().newPage();
	failOnErrors(second);
	await second.goto(study);
	await expect(second.getByText('Vous modifiez cette étude dans un autre onglet.')).toBeVisible();
	await expect(second.getByRole('button', { name: 'Modifier', exact: true })).toHaveCount(0);
	await second.getByRole('button', { name: 'Modifier ici' }).click();
	await expect(second.getByRole('button', { name: 'Terminer la modification' })).toBeVisible();

	// E03-REQ-58 — the first tab says when and why, and keeps the field, read-only.
	await expect(
		anna.getByText(
			new RegExp(`^Votre modification est passée dans un autre onglet à ${time}\\. Les saisies`)
		)
	).toBeVisible({ timeout: 8000 });
	await expect(lowPe).toHaveValue('77');
	await expect(lowPe).toHaveAttribute('readonly');
	await expect(anna.getByRole('button', { name: 'Terminer la modification' })).toHaveCount(0);
	await expect(anna.getByText('Vous modifiez cette étude dans un autre onglet.')).toBeVisible();

	await second.getByRole('button', { name: 'Terminer la modification' }).click();
	await expect(second.getByRole('button', { name: 'Modifier', exact: true })).toBeVisible();
	await second.close();
	await anna.getByRole('button', { name: 'Fermer' }).click();
	await expect(lowPe).toHaveCount(0);
});

test('an administrator ends a lock after seeing the last input, and the holder learns who', async () => {
	// Gina edits and types a value that she does not confirm.
	const edit = gina.getByRole('button', { name: 'Edit', exact: true });
	await expect(edit).toBeEnabled({ timeout: 8000 });
	await edit.click();
	const highPe = gina.getByLabel('Average high P/E', { exact: true });
	await highPe.fill('42');

	// E03-REQ-61, 62 — Anna sees the band of an administrator and confirms with the last input.
	await expect(
		anna.getByText(new RegExp(`^Gina modifie cette étude depuis ${time}\\. Vous pouvez la lire, ajouter une note, ou`))
	).toBeVisible({ timeout: 8000 });
	// The question is asked in the page; Annuler leaves Gina's editing open.
	const ask = anna.getByRole('dialog');
	await anna.getByRole('button', { name: 'Mettre fin à cette modification' }).click();
	await expect(ask).toContainText(
		new RegExp(`^Mettre fin à la modification de Gina \\? Sa dernière saisie date de ${time}\\.`)
	);
	await ask.getByRole('button', { name: 'Annuler' }).click();
	await expect(ask).toBeHidden();
	await expect(anna.getByRole('button', { name: 'Modifier', exact: true })).toBeDisabled();
	await anna.getByRole('button', { name: 'Mettre fin à cette modification' }).click();
	await ask.getByRole('button', { name: 'Mettre fin à la modification' }).click();
	await expect(anna.getByText('La modification de Gina a pris fin.')).toBeVisible();
	await expect(anna.getByRole('button', { name: 'Modifier', exact: true })).toBeEnabled();

	// E03-REQ-63, 58 — Gina's page names Anna, and keeps the value she typed.
	await expect(
		gina.getByText(new RegExp(`^Anna ended your editing at ${time}\\. Confirmed entries are saved\\.$`))
	).toBeVisible({ timeout: 8000 });
	await expect(highPe).toHaveValue('42');
	await expect(highPe).toHaveAttribute('readonly');
	await expect(gina.getByRole('button', { name: 'Edit again' })).toBeVisible();
	await expectSoundPage(gina);
});

test('the end warning offers Keep editing, and an end keeps the field not confirmed', async () => {
	// Editing again: the value typed before is in its field, and can be confirmed now.
	await gina.getByRole('button', { name: 'Edit again' }).click();
	const highPe = gina.getByLabel('Average high P/E', { exact: true });
	await expect(highPe).not.toHaveAttribute('readonly');
	await expect(highPe).toHaveValue('42');
	await highPe.press('Escape');
	await expect(highPe).toHaveValue('19.5');

	// E03-REQ-56 — two minutes before the end: the answer says 100 seconds are left.
	await gina.route(LOCK_STATE, async (route) => {
		if (route.request().method() !== 'GET') return route.continue();
		const response = await route.fetch();
		const state = await response.json();
		if (state.editor?.ends_at) {
			state.now = new Date(Date.parse(state.editor.ends_at) - 100_000).toISOString();
		}
		await route.fulfill({ response, json: state });
	});
	// A warning by its word and its sign, with a countdown (UX review 2026-12-18, item 8).
	const warning = gina.locator('[data-warning]');
	await expect(warning).toContainText(
		// Past midnight the page puts the date before the time.
		new RegExp(`^⚠\\s*Attention:\\s*Editing ends at (?:\\d\\d\\.\\d\\d\\.\\d{4} )?${time} without more input\\.`),
		{ timeout: 8000 }
	);
	await expect(warning.locator('[data-countdown]')).toHaveText(/^\(in 1 min \d\d s\)$/);
	const signalled = gina.waitForResponse((r) => r.url().endsWith('/lock/activity'));
	await gina.getByRole('button', { name: 'Keep editing' }).click();
	expect((await signalled).status()).toBe(204);
	await gina.unroute(LOCK_STATE);
	await expect(warning).toHaveCount(0, { timeout: 8000 });

	// E03-REQ-57, 58 — the lock ends without input: when and why, and the field not confirmed.
	const lowPe = gina.getByLabel('Average low P/E', { exact: true });
	await lowPe.fill('8');
	await gina.route(LOCK_STATE, async (route) => {
		if (route.request().method() !== 'GET') return route.continue();
		const response = await route.fetch();
		const state = await response.json();
		state.ended = { at: state.now, reason: 'idle', by: null };
		state.editor = null;
		await route.fulfill({ response, json: state });
	});
	await expect(
		gina.getByText(
			new RegExp(
				`^Editing ended at ${time} after 15 minutes without input\\. Confirmed entries are saved\\.$`
			)
		)
	).toBeVisible({ timeout: 8000 });
	await expect(lowPe).toHaveValue('8');
	await expect(lowPe).toHaveAttribute('readonly');
	await gina.unroute(LOCK_STATE);

	// "Edit again" takes the lock back; the value can still be confirmed or given back.
	await gina.getByRole('button', { name: 'Edit again' }).click();
	await expect(lowPe).not.toHaveAttribute('readonly');
	await lowPe.press('Escape');
	await gina.getByRole('button', { name: 'Finish editing' }).click();
	await expect(gina.getByRole('button', { name: 'Edit', exact: true })).toBeEnabled();
});

test('a session that ends or a network cut keeps the open field and says it is not saved', async () => {
	await gina.getByRole('button', { name: 'Edit', exact: true }).click();
	const lowPe = gina.getByLabel('Average low P/E', { exact: true });

	// E03-REQ-59 — the network fails during a save.
	await gina.route('**/app/studies/*/entries', (route) => route.abort());
	await lowPe.fill('7');
	await lowPe.press('Enter');
	await expect(gina.getByText(/^Not saved — The server does not answer/)).toBeVisible();
	await expect(lowPe).toHaveValue('7');
	await gina.unroute('**/app/studies/*/entries');

	// The session ends: the page stays, with the field and what to do.
	await gina.context().clearCookies();
	await lowPe.fill('6');
	await lowPe.press('Enter');
	await expect(gina.getByText(/^Not saved — Your session has ended/)).toBeVisible();
	await expect(gina.getByText(/^Your session has ended: what you type here is not saved\./)).toBeVisible();
	await expect(lowPe).toHaveValue('6');
	await expect(gina.getByRole('heading', { level: 1 })).toHaveText('Example Foods SA');

	// Signed in again in another tab, Retry saves the value.
	const again = await gina.context().newPage();
	await again.goto('/');
	await signIn(again, 'Gina', PASSWORD);
	await expect(again.getByRole('heading')).toHaveText('Welcome, Gina');
	await again.close();
	const saved = gina.waitForResponse((r) => r.url().endsWith('/entries'));
	await gina.getByRole('button', { name: 'Retry' }).click();
	expect((await saved).status()).toBe(200);
	await expect(gina.getByText(/^Saved at \d\d:\d\d$/)).toBeVisible();
	await expect(lowPe).toHaveValue('6');
	await expect(gina.getByText(/^Your session has ended/)).toHaveCount(0, { timeout: 8000 });

	// Every confirmed entry is there for the others.
	await gina.getByRole('button', { name: 'Finish editing' }).click();
	await iris.reload();
	await expect(judgments(iris, 'Judgments').getByText('6', { exact: true })).toBeVisible();
});
