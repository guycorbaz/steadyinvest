// The split feeds of the stand-in change between two runs (`EODHD_ANSWERS`, a copy of
// `docker/eodhd-stand-in`): a constructed 2:1 split of SPLT.SW, dated in 2025 and listed after the
// first feed, and one of HAND.SW dated today, after its typed figures. The watchlist, the studies
// and the "Data provider" page name them in both languages, an open study learns of them, the
// verdict of a validated study is hatched, and a member rejects them (E04-REQ-29, 30 and 32).
import { writeFileSync } from 'node:fs';
import { expect, test, type Page } from '@playwright/test';
import { expectSoundPage, failOnErrors, openAdministration, PASSWORD, signIn } from './page';

/** The split feed that the next request of the server reads. */
const serve = (symbol: string, entries: { date: string; split: string }[]) =>
	writeFileSync(`${process.env.EODHD_ANSWERS}/splits/${symbol}`, JSON.stringify(entries));

test.skip(
	!process.env.EODHD_ANSWERS,
	'EODHD_ANSWERS names the copy of docker/eodhd-stand-in that this test changes: run it with docker/test-image.sh'
);

/** Today in universal time, the day by which the server dates and announces a split. Within a
 * minute of midnight the test waits for the new day first, so that the feed written, the run and
 * every later read share one day whatever the time of the test. */
async function utcToday(): Promise<string> {
	const now = new Date();
	const midnight = Date.UTC(now.getUTCFullYear(), now.getUTCMonth(), now.getUTCDate() + 1);
	const left = midnight - now.getTime();
	if (left < 60_000) await new Promise((done) => setTimeout(done, left + 1_000));
	return new Date().toISOString().slice(0, 10);
}

const french = 'Split 2:1 du 02.06.2025 en attente de décision. Alertes de cours suspendues.';
const english = 'Split 2:1 of 02.06.2025 awaiting a decision. Price alerts suspended.';

/** The waiting splits that the page shows: a list holds one form for phones and one for wider
 * screens. */
const splits = (page: Page) => page.locator('[data-split="waiting"]').filter({ visible: true });
/** What the page says of the last decision. */
const said = (page: Page) => page.locator('[data-split="said"]').filter({ visible: true });

test('a waiting split suspends its security until a member rejects it', async ({
	page,
	browser
}) => {
	// Two fetches of four requests and a run of six, one a second; a minute more around midnight.
	test.setTimeout(210_000);
	failOnErrors(page);
	await page.goto('/');
	await signIn(page, 'Anna', PASSWORD);
	const menu = page.getByRole('navigation');

	// The first feed is empty: nothing waits.
	await menu.getByRole('link', { name: 'Liste de suivi' }).click();
	await page.getByLabel('Symbole avec le suffixe de sa bourse').fill('SPLT.SW');
	await page.getByRole('button', { name: 'Chercher la société' }).click();
	await page
		.getByRole('button', { name: 'Ajouter à la liste de suivi' })
		.click({ timeout: 30_000 });
	await expect(page.getByRole('rowheader', { name: /SPLT\.SW/ })).toBeVisible();
	await expect(splits(page)).toHaveCount(0);
	await menu.getByRole('link', { name: 'Études' }).click();
	await page.getByRole('link', { name: 'Nouvelle étude' }).click();
	const fromFetch = page.getByRole('region', { name: "À partir des données d'EODHD" });
	await fromFetch.getByLabel('Symbole avec le suffixe de sa bourse').fill('SPLT.SW');
	await fromFetch.getByRole('button', { name: 'Chercher la société' }).click();
	await fromFetch.getByRole('button', { name: "Créer l'étude" }).click({ timeout: 30_000 });
	await expect(page.getByRole('heading', { level: 1 })).toHaveText('Example Parts SA');
	await expect(splits(page)).toHaveCount(0);
	const study = page.url();

	// The study of HAND.SW, which `notes.test.ts` left validated: the full colour of its zone.
	await menu.getByRole('link', { name: 'Études' }).click();
	await page.getByRole('link', { name: 'Example Hand AG' }).click();
	const verdict = page.getByRole('region', { name: "Verdict de l'étude" });
	const zone = verdict.locator('[data-position]');
	await page.getByRole('button', { name: 'Modifier', exact: true }).click();
	await expect(page.getByText("Déjà validée, rien n'a changé depuis")).toBeVisible();
	await expect(zone).not.toHaveClass(/hatched/);

	// A run finds both splits; the study that stays open learns of its own, and is hatched.
	const today = await utcToday();
	serve('SPLT.SW', [{ date: '2025-06-02', split: '2.000000/1.000000' }]);
	serve('HAND.SW', [{ date: today, split: '3.000000/1.000000' }]);
	const other = await page.context().newPage();
	failOnErrors(other);
	await other.goto('/provider');
	await other.getByRole('button', { name: 'Mettre à jour maintenant' }).click();
	await expect(other.getByText(/^La mise à jour est terminée/)).toBeVisible({ timeout: 30_000 });
	await expect(splits(other)).toHaveCount(2);
	await expect(splits(page)).toContainText('Split 3:1', { timeout: 15_000 });
	await expect(zone).toHaveClass(/hatched/);
	await expect(verdict).toContainText('un split attend une décision');
	// Story 3.13 — the list says why its zone is provisional: this price is not stale.
	await other.goto('/studies');
	await expect(
		other.getByRole('row').filter({ hasText: 'Example Hand AG' }).getByRole('cell').first()
	).toHaveText(/, provisoire : split en attente de confirmation$/);
	const before = page.getByRole('list', { name: /^Avant de valider/ }).getByRole('listitem');
	await expect(before.first()).toHaveText(
		/^Split 3:1 du \d\d\.\d\d\.\d{4} en attente de décision\s*$/
	);
	await expectSoundPage(page);

	// Another page rejects it while this one asks: the refusal is shown, then said, and nothing waits.
	await page.evaluate(() => window.scrollTo(0, document.body.scrollHeight / 2));
	await page.getByRole('button', { name: /^Rejeter le split 3:1/ }).click();
	const question = page.getByRole('dialog');
	await expect(question).toContainText("n'est pas un split de ces actions");
	await other.goto('/watchlist');
	await other.getByRole('button', { name: /^Rejeter le split 3:1/ }).click();
	// The other split has its own question: the answer to this one leaves it alone.
	await other.getByRole('dialog').getByRole('button', { name: 'Rejeter' }).click();
	await expect(said(other)).toContainText('HAND.SW');
	await expect(said(other)).toBeFocused();
	// E03-REQ-158 — the message is said first, then the list is read again: wait for that read
	// (one split left) before reading its text, which a strict locator would refuse at once
	// while the rejected split is still shown.
	await expect(splits(other)).toHaveCount(1);
	await expect(splits(other)).toContainText(french);
	await question.getByRole('button', { name: 'Rejeter' }).click();
	const gone = "Ce split n'attend plus de décision.";
	await expect(question).toContainText(gone);
	await expect(splits(page)).toHaveCount(0);
	await question.getByRole('button', { name: 'Annuler' }).click();
	await expect(said(page)).toHaveText(gone);
	await expect(said(page)).toBeFocused();
	await expect(said(page)).toBeInViewport();
	await expect(zone).not.toHaveClass(/hatched/);
	await page.getByRole('button', { name: 'Terminer la modification' }).click();
	await other.close();

	// The other one, in French, then in English from the "Data provider" page to the study.
	await menu.getByRole('link', { name: 'Liste de suivi' }).click();
	await expect(splits(page)).toContainText(french);
	await expect(page.getByRole('rowheader', { name: /SPLT\.SW/ })).not.toContainText('Split');
	await expectSoundPage(page);
	await openAdministration(page, 'Fournisseur de données');
	await expect(splits(page)).toContainText(french);
	await page.getByLabel('Langue').selectOption('en');
	await expect(splits(page)).toContainText(english);
	await expectSoundPage(page);
	await splits(page).getByRole('link', { name: 'SPLT.SW' }).click();
	await expect(page).toHaveURL(study);
	await expect(splits(page)).toContainText(english);
	const bar = page.getByRole('region', { name: 'Verdict' });
	await expect(bar).toContainText('a split awaits a decision');
	await expect(bar.locator('[data-integrity]')).toHaveClass(/hatched/);

	// A phone names the split and decides nothing.
	await page.setViewportSize({ width: 390, height: 844 });
	const reject = page.getByRole('button', { name: 'Reject the split 2:1 of 02.06.2025, SPLT.SW' });
	for (const address of ['/watchlist', study]) {
		await page.goto(address);
		await expect(splits(page)).toContainText(english);
		await expect(reject).toHaveCount(0);
		expect(await page.evaluate(() => document.documentElement.scrollWidth)).toBeLessThanOrEqual(
			390
		);
		await expectSoundPage(page);
	}
	await page.setViewportSize({ width: 1280, height: 720 });

	// Iris (read-only, created by `shared.test.ts`) reads the sentence and has no button.
	const iris = await (await browser.newContext()).newPage();
	failOnErrors(iris);
	await iris.goto('/');
	await signIn(iris, 'Iris', PASSWORD);
	await expect(iris.getByRole('heading')).toHaveText('Welcome, Iris');
	for (const address of ['/watchlist', study]) {
		await iris.goto(address);
		await expect(splits(iris)).toContainText(english);
		await expect(iris.getByRole('button', { name: /^Reject/ })).toHaveCount(0);
	}
	await iris.context().close();

	// A session that ended while the fields are open rejects nothing, and says no rejection.
	await page.getByRole('button', { name: 'Edit', exact: true }).click();
	await expect(page.getByRole('button', { name: 'Finish editing' })).toBeVisible();
	await page.route('**/rejection', (route) =>
		route.fulfill({ status: 401, json: { code: 'not_signed_in', params: {} } })
	);
	await reject.click();
	await page.getByRole('dialog').getByRole('button', { name: 'Reject' }).click();
	await expect(page.getByText(/^Your session has ended/)).toBeVisible();
	await expect(said(page)).toHaveCount(0);
	await expect(splits(page)).toHaveCount(1);
	await page.unroute('**/rejection');
	await page.goto(study);

	// The question first; "Cancel" leaves the split waiting.
	await reject.click();
	const asked = page.getByRole('dialog', {
		name: 'Reject the split 2:1 of 02.06.2025, SPLT.SW?'
	});
	await expect(asked).toContainText('A rejection is final');
	await expectSoundPage(page);
	await asked.getByRole('button', { name: 'Cancel' }).click();
	await expect(asked).toHaveCount(0);
	await expect(splits(page)).toHaveCount(1);

	// Two clicks send one rejection; Escape, even twice, does not hide its answer.
	let sent = 0;
	let answer = () => {};
	const held = new Promise<void>((resolve) => (answer = resolve));
	await page.route('**/rejection', async (route) => {
		sent += 1;
		await held;
		await route.continue();
	});
	await reject.click();
	await asked.getByRole('button', { name: 'Reject' }).dblclick();
	await expect.poll(() => sent).toBe(1);
	await page.keyboard.press('Escape');
	await page.keyboard.press('Escape');
	await expect(asked).toBeVisible();
	await expect(asked.getByRole('button', { name: 'Cancel' })).toBeDisabled();
	answer();
	await expect(said(page)).toHaveText('Split 2:1 of 02.06.2025 rejected, SPLT.SW.');
	await expect(said(page)).toBeFocused();
	expect(sent).toBe(1);
	await expect(splits(page)).toHaveCount(0);
	await expect(bar).not.toContainText('split awaits');

	await menu.getByRole('link', { name: 'Watchlist' }).click();
	await expect(page.getByRole('rowheader', { name: /SPLT\.SW/ })).toBeVisible();
	await expect(splits(page)).toHaveCount(0);
	await openAdministration(page, 'Data provider');
	await expect(page.getByRole('heading', { name: 'Updates' })).toBeVisible();
	await expect(splits(page)).toHaveCount(0);
	await page.getByLabel('Language').selectOption('fr'); // as the next tests expect it
	await expect(page.getByRole('button', { name: 'Se déconnecter' })).toBeVisible();
});
