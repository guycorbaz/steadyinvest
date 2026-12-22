// Shared studies, story 14 — a member archives a study and brings it back (E03-REQ-187 to 199).
// Anna (administrator, French) archives the study of WLB.SW, made by `watchlist-study.test.ts` and
// neither held nor followed, with a reason: the banner, the read-only page, the list that leaves
// it out until « Afficher les archivées » is ticked (kept after a reload), a phone without
// « Ressortir », and Rosa (read-only, made by `portfolio.test.ts`) who reads it. Anna brings it
// back by hand, archives it again, then buys one share in the portfolio: the buy asks first, records
// nothing when she declines, and brings the study back when she confirms; the history says so. The
// buy is cancelled at the end, so that WLB.SW is held by nobody; whatever fails on the way, the
// end leaves WLB.SW neither held nor archived, for the tests that follow.
import { expect, test, type Browser, type Page } from '@playwright/test';
import { expectSoundPage, failOnErrors, PASSWORD, signIn, speak } from './page';

const DAY = /\d\d\.\d\d\.\d{4}/.source;
const origin = () => ({ origin: process.env.STEADYINVEST_URL! });

async function studyId(page: Page): Promise<string> {
	const answer = await page.request.get('/app/studies');
	expect(answer.ok()).toBe(true);
	const lines: { id: string; symbol: string }[] = (await answer.json()).studies;
	return lines.find((l) => l.symbol === 'WLB.SW')!.id;
}

/** The next question of the page, answered as it opens; what it asked. */
function answer(page: Page, accept: boolean): { asked: string } {
	const said = { asked: '' };
	page.once('dialog', (dialog) => {
		said.asked = dialog.message();
		void (accept ? dialog.accept() : dialog.dismiss());
	});
	return said;
}

type Line = {
	id: string;
	number: number;
	kind: string;
	money: { trade: { security: { symbol: string } } | null };
	reversed_by: unknown;
};

/** The entries of WLB.SW that still stand: neither cancelled nor corrected, nor themselves reversals. */
async function standing(page: Page): Promise<Line[]> {
	const answer = await page.request.get('/app/portfolio');
	expect(answer.ok()).toBe(true);
	return ((await answer.json()).entries as Line[]).filter(
		(e) => e.kind !== 'reversal' && !e.reversed_by && e.money.trade?.security.symbol === 'WLB.SW'
	);
}

/** WLB.SW as the tests that follow expect it: held by nobody, its study not archived. A study
 * that is not archived answers `not_archived`, which changes nothing. */
async function leaveAsFound(page: Page, id: string) {
	// Newest first: a sell is cancelled before the buy it sold. Confirmed, so that a cancellation
	// that makes WLB.SW held again while its study is archived is not refused.
	for (const entry of await standing(page)) {
		const cancelled = await page.request.post(`/app/portfolio/entries/${entry.id}/cancellation`, {
			headers: origin(),
			data: { key: crypto.randomUUID(), reason: 'test', confirm_archived: true }
		});
		expect.soft(cancelled.ok(), `cancellation of entry ${entry.number}`).toBe(true);
	}
	await page.request.post(`/app/studies/${id}/bring-back`, { headers: origin(), data: {} });
}

async function archive(page: Page, reason: string) {
	await page.getByRole('button', { name: 'Archiver', exact: true }).click();
	// The focus goes to the reason, then to the banner that replaces the pressed button.
	const field = page.getByLabel("Raison, s'il y en a une (500 caractères au plus)");
	await expect(field).toBeFocused();
	await field.fill(reason);
	await page.getByRole('button', { name: "Archiver l'étude", exact: true }).click();
	await expect(page.getByText("L'étude est archivée.", { exact: true })).toBeVisible();
	await expect(page.locator('[data-archived-banner]')).toBeFocused();
}

test('a member archives a study, reads it, brings it back, and a buy brings it back too', async ({ page, browser }) => {
	test.setTimeout(180_000);
	failOnErrors(page);
	await page.setViewportSize({ width: 1280, height: 900 });
	await page.goto('/');
	await signIn(page, 'Anna', PASSWORD);
	await speak(page, 'fr');
	const id = await studyId(page);
	// A run cut short earlier may have left WLB.SW held or archived: as found, first.
	await leaveAsFound(page, id);
	try {
		await walk(page, browser, id);
	} finally {
		// Never hides the failure of the walk: a failure here is soft.
		await leaveAsFound(page, id).catch((e) => expect.soft(String(e)).toBe(''));
	}
	expect(await standing(page)).toHaveLength(0);
});

async function walk(page: Page, browser: Browser, id: string) {
	await page.goto(`/studies/${id}`);
	await expect(page.getByRole('heading', { level: 1 })).toHaveText('Watchlist B Example SA');

	// E03-REQ-187, 192, 194 — archived with its reason; the page reads only, notes aside.
	await archive(page, 'Plus suivie par le club');
	const banner = page.locator('[data-archived-banner]');
	await expect(banner).toContainText(new RegExp(`Archivée par Anna le ${DAY}`));
	await expect(banner).toContainText('Raison : Plus suivie par le club');
	await expect(banner).toContainText('Lecture seule : la ressortir pour la modifier.');
	await expect(page.getByRole('button', { name: 'Modifier', exact: true })).toHaveCount(0);
	await expect(page.getByRole('button', { name: 'Archiver', exact: true })).toHaveCount(0);
	await expect(page.getByRole('button', { name: 'Ressortir', exact: true })).toBeVisible();
	await expect(page.getByRole('button', { name: 'Ajouter une note' }).first()).toBeVisible();
	await expectSoundPage(page);
	// A phone reads the banner, without « Ressortir ».
	await page.setViewportSize({ width: 390, height: 844 });
	await expect(banner).toBeVisible();
	await expect(page.getByRole('button', { name: 'Ressortir', exact: true })).toBeHidden();
	await page.setViewportSize({ width: 1280, height: 900 });
	// In English too.
	await speak(page, 'en');
	await expect(banner).toContainText(new RegExp(`Archived by Anna on ${DAY}`));
	await speak(page, 'fr');

	// E03-REQ-193 — the list leaves it out until asked, and keeps the choice after a reload.
	await page.getByRole('navigation').getByRole('link', { name: 'Études' }).click();
	await expect(page.getByRole('heading', { level: 1 })).toHaveText('Études');
	const row = page.getByRole('row').filter({ hasText: 'WLB.SW' });
	await expect(row).toHaveCount(0);
	const show = page.getByRole('checkbox', { name: 'Afficher les archivées' });
	await show.check();
	await expect(row.locator('[data-archived]')).toHaveText(new RegExp(`Archivée le ${DAY}`));
	await page.reload();
	await expect(show).toBeChecked();
	await expect(row).toHaveCount(1);
	await show.uncheck();
	await expect(row).toHaveCount(0);

	// A read-only member reads the archived study, and its banner.
	const rosa = await (await browser.newContext()).newPage();
	try {
		failOnErrors(rosa);
		await rosa.goto('/');
		await signIn(rosa, 'Rosa', PASSWORD);
		await speak(rosa, 'fr');
		await rosa.goto(`/studies/${id}`);
		await expect(rosa.locator('[data-archived-banner]')).toContainText('Archivée par Anna');
		await expect(rosa.getByRole('button', { name: 'Ressortir', exact: true })).toHaveCount(0);
	} finally {
		await rosa.context().close();
	}

	// E03-REQ-190 — « Ressortir »: as it was.
	await page.goto(`/studies/${id}`);
	await page.getByRole('button', { name: 'Ressortir', exact: true }).click();
	await expect(page.getByText("L'étude est ressortie.", { exact: true })).toBeVisible();
	await expect(page.locator('[data-archived-banner]')).toHaveCount(0);
	await expect(page.getByRole('heading', { level: 1 })).toBeFocused();
	await expect(page.getByRole('button', { name: 'Modifier', exact: true })).toBeVisible();

	// E03-REQ-197 — archived again, a buy asks first, and brings the study back once confirmed.
	await archive(page, 'Trop chère');
	await page.goto('/portfolio');
	await page.getByRole('button', { name: 'Achat', exact: true }).click();
	await page.getByLabel('Compte bancaire', { exact: true }).selectOption({ label: 'UBS CHF (CHF)' });
	await page.getByLabel('Titre', { exact: true }).fill('WLB.SW');
	await page.getByLabel('Quantité', { exact: true }).fill('1');
	await page.getByLabel('Cours en CHF', { exact: true }).fill('10');
	await page.getByLabel('Frais en CHF').fill('0');
	await expect(page.locator('[data-security-of]')).toContainText('Watchlist B Example SA');
	await expect(page.getByRole('textbox', { name: 'Montant réglé en CHF', exact: true })).toHaveValue(/^10[.,]00$/);
	const question = "WLB.SW : l'étude de ce titre est archivée. Cette écriture la ressortira. Confirmer ?";
	const declined = answer(page, false);
	await page.getByRole('button', { name: 'Enregistrer', exact: true }).click();
	await expect.poll(() => declined.asked).toBe(question);
	await expect(page.locator('[data-done]')).toHaveCount(0);
	const confirmed = answer(page, true);
	await page.getByRole('button', { name: 'Enregistrer', exact: true }).click();
	await expect(page.locator('[data-done]')).toHaveText(/^L'écriture \d+ est enregistrée\.$/);
	expect(confirmed.asked).toBe(declined.asked);
	const number = /\d+/.exec((await page.locator('[data-done]').textContent())!)![0];

	await page.goto(`/studies/${id}`);
	await expect(page.locator('[data-archived-banner]')).toHaveCount(0);
	await page.getByRole('button', { name: 'Historique', exact: true }).click();
	await expect(
		page.getByText(`Ressortie automatiquement : titre de nouveau détenu (écriture ${number} du portefeuille)`)
	).toBeVisible();
	await expect(page.getByText('Archivée : Trop chère')).toBeVisible();
	// The buy stands; the end of the test cancels it, so that WLB.SW is held by nobody again.
	expect((await standing(page)).map((e) => String(e.number))).toEqual([number]);
}
