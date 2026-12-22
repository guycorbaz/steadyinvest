// E03-REQ-200, 203, 204 — « Créer l'étude » on a watchlist row without a study. WLA.SW and WLB.SW,
// constructed for the stand-in, are followed from the watchlist; Anna (administrator, French)
// creates the study of WLA.SW from its row, which sends no fetch, and lands on it; the study of
// WLB.SW is created in another window first, so that her click opens it and says that it existed.
// A phone shows no such button. Both rows leave the watchlist at the end; their studies stay. The
// rows never fetched or unknown to EODHD are checked in `proposals.test.ts`. The study of WLB.SW,
// archived for a moment, keeps its row and says so.
import { expect, test, type Page, type Request } from '@playwright/test';
import { expectSoundPage, failOnErrors, PASSWORD, signIn, speak } from './page';

const origin = () => ({ origin: process.env.STEADYINVEST_URL! });

async function follow(page: Page, symbol: string) {
	await page.getByLabel('Symbole avec le suffixe de sa bourse').fill(symbol);
	await page.getByRole('button', { name: 'Chercher la société' }).click();
	await page.getByRole('button', { name: 'Ajouter à la liste de suivi' }).click({ timeout: 30_000 });
	await expect(page.getByText(`${symbol} est dans la liste de suivi.`)).toBeVisible();
}

test.afterEach(async ({ page }) => {
	for (const ticker of ['WLA.SW', 'WLB.SW']) {
		await page.request.post('/app/watchlist/remove', { headers: origin(), data: { ticker } });
	}
});

test('a member creates the study from its watchlist row', async ({ page }) => {
	test.setTimeout(180_000);
	failOnErrors(page);
	await page.setViewportSize({ width: 1280, height: 900 });
	await page.goto('/');
	await signIn(page, 'Anna', PASSWORD);
	await speak(page, 'fr');
	await page.getByRole('navigation').getByRole('link', { name: 'Liste de suivi' }).click();
	await follow(page, 'WLA.SW');
	await follow(page, 'WLB.SW');

	// E03-REQ-203 — not on a phone, like every entry of the watchlist.
	const createA = page.getByRole('button', { name: "Créer l'étude de WLA.SW" });
	await expect(createA).toBeVisible();
	await expect(createA).not.toHaveAttribute('aria-disabled');
	await page.setViewportSize({ width: 390, height: 844 });
	await expect(page.locator('[data-card]').filter({ hasText: 'WLA.SW' })).toBeVisible();
	await expect(page.getByRole('button', { name: /^Créer l'étude/ })).toHaveCount(0);
	await page.setViewportSize({ width: 1280, height: 900 });
	await expectSoundPage(page);
	// In English too.
	await speak(page, 'en');
	await expect(page.getByRole('button', { name: 'Create the study of WLA.SW' })).toHaveText(
		'Create the study'
	);
	await speak(page, 'fr');

	// E03-REQ-200, 204 — the click creates the study and opens it; nothing is fetched.
	const sent: string[] = [];
	const counted = (r: Request) => {
		if (r.method() === 'POST') sent.push(new URL(r.url()).pathname);
	};
	page.on('request', counted);
	await createA.click();
	await expect(page.getByRole('heading', { level: 1 })).toHaveText('Watchlist A Example SA');
	page.off('request', counted);
	expect(sent).toEqual(['/app/studies']);
	await expect(page.getByText('Cette étude existait déjà', { exact: false })).toHaveCount(0);
	const study = new URL(page.url()).pathname;

	// The row now links to its study and offers no creation.
	await page.getByRole('navigation').getByRole('link', { name: 'Liste de suivi' }).click();
	const rowA = page.locator('tbody').filter({ hasText: 'WLA.SW' });
	await expect(rowA.getByRole('link', { name: 'WLA.SW' })).toHaveAttribute('href', study);
	await expect(rowA.getByRole('button', { name: /^Créer l'étude/ })).toHaveCount(0);

	// E03-REQ-200 — another window created the study of WLB.SW meanwhile: the click opens it and
	// the page says that it existed, in the member's language.
	const other = await page.request.post('/app/studies', {
		headers: origin(),
		data: { ticker: 'WLB.SW' }
	});
	expect(other.ok()).toBe(true);
	const made = (await other.json()).id;
	await page.getByRole('button', { name: "Créer l'étude de WLB.SW" }).click();
	await expect(page.getByRole('heading', { level: 1 })).toHaveText('Watchlist B Example SA');
	expect(new URL(page.url()).pathname).toBe(`/studies/${made}`);
	await expect(page.getByRole('status').filter({ hasText: 'Cette étude existait déjà' })).toHaveText(
		"Cette étude existait déjà : elle s'ouvre telle quelle."
	);
	await expectSoundPage(page);

	// E03-REQ-195, 203 — its study archived, the followed row stays and keeps its study link, which
	// says that the study is archived.
	const archived = await page.request.post(`/app/studies/${made}/archive`, {
		headers: origin(),
		data: {}
	});
	expect(archived.ok()).toBe(true);
	await page.getByRole('navigation').getByRole('link', { name: 'Liste de suivi' }).click();
	const rowB = page.locator('tbody').filter({ hasText: 'WLB.SW' });
	// One link, which says both (a11y: never two links to one study side by side).
	await expect(rowB.getByRole('link', { name: 'WLB.SW, étude archivée', exact: true })).toHaveAttribute(
		'href',
		`/studies/${made}`
	);
	await expect(rowB.getByRole('link', { name: 'étude archivée', exact: true })).toHaveCount(0);
	await expect(rowA.getByRole('link', { name: 'étude archivée' })).toHaveCount(0);
	const back = await page.request.post(`/app/studies/${made}/bring-back`, {
		headers: origin(),
		data: {}
	});
	expect(back.ok()).toBe(true);
});
