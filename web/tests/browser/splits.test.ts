// Anna follows SPLT.SW, whose constructed split feed holds a 2:1 split that no member decided yet
// (`docker/eodhd-stand-in/splits/SPLT.SW`, dated in 2099 to come after any first fetch). The watchlist, the study and the "Data provider" page
// name it in both languages, the verdict is hatched with it as reason, and Anna rejects it
// (E04-REQ-29, 30 and 32).
import { expect, test, type Page } from '@playwright/test';
import { expectSoundPage, failOnErrors, openAdministration, PASSWORD, signIn } from './page';

const french =
	'Split 2:1 du 04.01.2099 en attente de confirmation. Alertes de cours suspendues.';
const english = 'Split 2:1 of 04.01.2099 awaiting confirmation. Price alerts suspended.';

/** The splits that the page shows: a list holds one form for phones and one for wider screens. */
const splits = (page: Page) => page.locator('[data-waiting-split]').filter({ visible: true });

test('a waiting split is named on three pages until a member rejects it', async ({ page, browser }) => {
	test.setTimeout(90_000); // two fetches of four requests, one a second
	failOnErrors(page);
	await page.goto('/');
	await signIn(page, 'Anna', PASSWORD);
	const menu = page.getByRole('navigation');

	await menu.getByRole('link', { name: 'Liste de suivi' }).click();
	await page.getByLabel('Symbole avec le suffixe de sa bourse').fill('SPLT.SW');
	await page.getByRole('button', { name: 'Chercher la société' }).click();
	await page.getByRole('button', { name: 'Ajouter à la liste de suivi' }).click({ timeout: 30_000 });
	await expect(splits(page)).toContainText(french);
	await expectSoundPage(page);

	await menu.getByRole('link', { name: 'Études' }).click();
	await page.getByRole('link', { name: 'Nouvelle étude' }).click();
	const fromFetch = page.getByRole('region', { name: "À partir des données d'EODHD" });
	await fromFetch.getByLabel('Symbole avec le suffixe de sa bourse').fill('SPLT.SW');
	await fromFetch.getByRole('button', { name: 'Chercher la société' }).click();
	await fromFetch.getByRole('button', { name: "Créer l'étude" }).click({ timeout: 30_000 });
	await expect(page.getByRole('heading', { level: 1 })).toHaveText('Example Parts SA');
	await expect(splits(page)).toContainText(french);
	const verdict = page.getByRole('region', { name: 'Verdict' });
	await expect(verdict).toContainText('un split attend une confirmation');
	await expect(verdict.locator('[data-integrity]')).toHaveClass(/hatched/);
	await expect(verdict.locator('[data-integrity]')).toHaveAttribute('data-integrity', 'provisional');
	await expectSoundPage(page);
	const study = page.url();

	await openAdministration(page, 'Fournisseur de données');
	await expect(splits(page)).toContainText(french);

	// The same in English, and the link of the page leads to the study.
	await page.getByLabel('Langue').selectOption('en');
	await expect(splits(page)).toContainText(english);
	await expectSoundPage(page);
	await splits(page).getByRole('link', { name: 'SPLT.SW' }).click();
	await expect(page).toHaveURL(study);
	await expect(splits(page)).toContainText(english);
	await expect(page.getByRole('region', { name: 'Verdict' })).toContainText(
		'a split awaits confirmation'
	);
	await menu.getByRole('link', { name: 'Watchlist' }).click();
	await expect(splits(page)).toContainText(english);

	// A phone names the split and decides nothing.
	await page.setViewportSize({ width: 390, height: 844 });
	const reject = page.getByRole('button', { name: 'Reject the split 2:1 of 04.01.2099, SPLT.SW' });
	for (const address of ['/watchlist', study]) {
		await page.goto(address);
		await expect(splits(page)).toContainText(english);
		await expect(reject).toHaveCount(0);
		expect(await page.evaluate(() => document.documentElement.scrollWidth)).toBeLessThanOrEqual(390);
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
	await expect(page.getByText('rejected, SPLT.SW')).toHaveCount(0);
	await expect(splits(page)).toHaveCount(1);
	await page.unroute('**/rejection');
	await page.goto(study);

	// The question first; "Cancel" leaves the split waiting.
	await reject.click();
	const question = page.getByRole('dialog', {
		name: 'Reject the split 2:1 of 04.01.2099, SPLT.SW?'
	});
	await expect(question).toContainText('no price and no judgment changes');
	await expectSoundPage(page);
	await question.getByRole('button', { name: 'Cancel' }).click();
	await expect(question).toHaveCount(0);
	await expect(splits(page)).toHaveCount(1);
	await reject.click();
	await question.getByRole('button', { name: 'Reject' }).click();
	await expect(page.getByText('Split 2:1 of 04.01.2099 rejected, SPLT.SW.')).toBeVisible();
	await expect(splits(page)).toHaveCount(0);
	await expect(page.getByRole('region', { name: 'Verdict' })).not.toContainText('split');

	await menu.getByRole('link', { name: 'Watchlist' }).click();
	await expect(page.getByRole('rowheader', { name: /SPLT\.SW/ })).toBeVisible();
	await expect(splits(page)).toHaveCount(0);
	await openAdministration(page, 'Data provider');
	await expect(page.getByRole('heading', { name: 'Updates' })).toBeVisible();
	await expect(splits(page)).toHaveCount(0);
	await page.getByLabel('Language').selectOption('fr'); // as the next tests expect it
	await expect(page.getByRole('button', { name: 'Se déconnecter' })).toBeVisible();
});
