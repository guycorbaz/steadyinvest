// A member confirms a split and the study moves to the new shares (epic 4, story 8). CNF.SW of the
// stand-in, constructed for this test as a copy of RVW.SW, has 100 shares; Anna studies it and
// types her estimated earnings per share. The test then serves a 2:1 split dated today in
// universal time (`EODHD_ANSWERS`, a copy of `docker/eodhd-stand-in`), listed after the first feed:
// a run makes it wait. Iris (read-only, created by `shared.test.ts`) has no Confirm button, nor
// has a phone. Anna asks to confirm it: the question shows each value before and after, in her
// number format; the provider has not restated its figures yet, so the confirmation is refused
// with the reason, in the question. The test serves the statements on 200 shares, Anna confirms,
// the focus goes to what happened, her estimates are halved, the upside/downside stays the same,
// and the history names the split and Anna in both languages (E04-REQ-84 to 88, 92, 95, 99).
// The study of CNF.SW stays, as every study does: no later test reads it. The stand-in serves the
// first statements and an empty split feed again, CNF.SW leaves the watchlist, Iris's browser
// closes, the lock ends and Anna reads French after the test, whether it passed or not.
import { readFileSync, writeFileSync } from 'node:fs';
import { expect, test, type BrowserContext } from '@playwright/test';
import { expectSoundPage, failOnErrors, PASSWORD, signIn } from './page';

test.skip(
	!process.env.EODHD_ANSWERS,
	'EODHD_ANSWERS names the copy of docker/eodhd-stand-in that this test changes: run it with docker/test-image.sh'
);

const statementsFile = () => `${process.env.EODHD_ANSWERS}/fundamentals/CNF.SW`;
/** The statements of CNF.SW as the stand-in serves them before the test. */
let served = '';
/** The split feed of CNF.SW that the next request of the server reads. */
const serveSplits = (entries: { date: string; split: string }[]) =>
	writeFileSync(`${process.env.EODHD_ANSWERS}/splits/CNF.SW`, JSON.stringify(entries));

/** The statements of CNF.SW restated for a 2:1 split: twice the shares, the same amounts. */
function restate() {
	const file = statementsFile();
	if (served === '') served = readFileSync(file, 'utf8');
	const company = JSON.parse(served);
	for (const year of Object.values(company.Financials.Balance_Sheet.yearly) as {
		commonStockSharesOutstanding: string;
	}[])
		year.commonStockSharesOutstanding = '200';
	writeFileSync(file, JSON.stringify(company, null, 1));
}

let study = '';
/** The browser of Iris, closed after the test whatever happened. */
let irisContext: BrowserContext | null = null;

// Whatever happened, the later tests meet what they met before.
test.afterEach(async ({ browser }) => {
	await irisContext?.close();
	irisContext = null;
	if (served === '' && process.env.EODHD_ANSWERS) served = readFileSync(statementsFile(), 'utf8');
	if (served !== '') writeFileSync(statementsFile(), served);
	served = '';
	if (process.env.EODHD_ANSWERS) serveSplits([]);
	const page = await browser.newPage();
	await page.goto('/');
	await signIn(page, 'Anna', PASSWORD);
	await page.getByLabel(/^(Langue|Language)$/).selectOption('fr');
	await expect(page.getByLabel('Langue')).toBeVisible();
	await page.getByRole('navigation').getByRole('link', { name: 'Liste de suivi' }).click();
	const remove = page.getByRole('button', { name: 'Retirer CNF.SW de la liste de suivi' });
	await page.waitForLoadState('networkidle');
	if ((await remove.count()) > 0) {
		await remove.click();
		await expect(page.getByText(/^CNF\.SW n'est plus dans la liste de suivi/)).toBeVisible();
	}
	if (study !== '') {
		// A lock left by a failed test ends; "Terminer la modification" shows only to its holder.
		await page.goto(study);
		await page.waitForLoadState('networkidle');
		const finish = page.getByRole('button', { name: 'Terminer la modification' });
		const edit = page.getByRole('button', { name: 'Modifier', exact: true });
		if ((await edit.count()) > 0) {
			await edit.click();
			await finish.click();
		}
	}
	await page.close();
});

test('a member confirms a split and the study moves to the new shares', async ({
	page,
	browser
}) => {
	// Three fetches, a run and a few entries; the cleanup after the test shares this time.
	test.setTimeout(300_000);
	failOnErrors(page);
	await page.goto('/');
	await signIn(page, 'Anna', PASSWORD);
	await page.getByLabel(/^(Langue|Language)$/).selectOption('fr');
	const menu = page.getByRole('navigation');

	await menu.getByRole('link', { name: 'Liste de suivi' }).click();
	await page.getByLabel('Symbole avec le suffixe de sa bourse').fill('CNF.SW');
	await page.getByRole('button', { name: 'Chercher la société' }).click();
	await page
		.getByRole('button', { name: 'Ajouter à la liste de suivi' })
		.click({ timeout: 30_000 });
	await expect(page.getByRole('rowheader', { name: /CNF\.SW/ })).toBeVisible();
	await menu.getByRole('link', { name: 'Études' }).click();
	await page.getByRole('link', { name: 'Nouvelle étude' }).click();
	const fromFetch = page.getByRole('region', { name: "À partir des données d'EODHD" });
	await fromFetch.getByLabel('Symbole avec le suffixe de sa bourse').fill('CNF.SW');
	await fromFetch.getByRole('button', { name: 'Chercher la société' }).click();
	await fromFetch.getByRole('button', { name: "Créer l'étude" }).click({ timeout: 30_000 });
	await expect(page.getByRole('heading', { level: 1 })).toHaveText('Example Split Confirmed SA');
	study = page.url();

	// The judgments that the verdict uses, two of them per share.
	await page.getByRole('button', { name: 'Modifier', exact: true }).click();
	for (const [label, value] of [
		['C/B moyen haut', '20'],
		['C/B moyen bas', '10'],
		['Bénéfice par action estimé haut', '13'],
		['Bénéfice par action estimé bas', '8.5']
	]) {
		await page.getByLabel(label!, { exact: true }).fill(value!);
		const answered = page.waitForResponse((r) => /\/entries$/.test(r.url()));
		await page.keyboard.press('Tab');
		expect((await answered).status()).toBe(200);
	}
	await page.getByRole('button', { name: 'Terminer la modification' }).click();
	const ratio = page.locator('#study-verdict').getByText(/^Hausse\/baisse /);

	// A 2:1 split dated today in universal time, listed after the first feed: a run makes it wait.
	// The price of the last session, before it, reads on the new shares once it is confirmed.
	const today = new Date().toISOString().slice(0, 10);
	const [year, month, day] = today.split('-');
	const shown = `${day}.${month}.${year}`;
	serveSplits([{ date: today, split: '2.000000/1.000000' }]);
	await menu.getByRole('link', { name: 'Liste de suivi' }).click();
	await page.getByRole('button', { name: 'Mettre à jour CNF.SW' }).click();
	await expect(page.getByText('CNF.SW est mis à jour.')).toBeVisible({ timeout: 60_000 });
	await page.goto(study);
	const confirm = page.getByRole('button', {
		name: `Confirmer le split 2:1 du ${shown}, CNF.SW`
	});
	await expect(confirm).toBeVisible();
	// The verdict before the split, with the price of the run (a later session than the fetch's).
	const before = await ratio.textContent();

	// A read-only member, and a phone, decide nothing.
	irisContext = await browser.newContext();
	const iris = await irisContext.newPage();
	failOnErrors(iris);
	await iris.goto('/');
	await signIn(iris, 'Iris', PASSWORD);
	await expect(iris.getByRole('navigation')).toBeVisible();
	await iris.goto(study);
	await expect(iris.locator('[data-split="waiting"]')).toBeVisible();
	await expect(iris.getByRole('button', { name: /split/i })).toHaveCount(0);
	await page.setViewportSize({ width: 390, height: 900 });
	await expect(page.locator('[data-split="waiting"]')).toBeVisible();
	await expect(confirm).toHaveCount(0);
	await page.setViewportSize({ width: 1280, height: 900 });

	// E04-REQ-85 — the question shows each value per share before and after.
	await confirm.click();
	const asked = page.getByRole('dialog', {
		name: `Confirmer le split 2:1 du ${shown}, CNF.SW ?`
	});
	const values = asked.locator('[data-split="values"]');
	await expect(values.getByRole('row', { name: /^Bénéfice par action estimé haut/ })).toContainText(
		/6[.,]5/
	);
	await expect(values.getByRole('row', { name: /^Bénéfice par action estimé bas/ })).toContainText(
		/4[.,]25/
	);
	await expect(asked).toContainText('Une confirmation est définitive');
	await expectSoundPage(page);

	// E04-REQ-88 — the provider has not divided its figures yet: refused in the question, the split
	// still waits.
	await asked.getByRole('button', { name: 'Confirmer', exact: true }).click();
	await expect(asked.getByRole('alert')).toHaveText(
		/^Le fournisseur n'a pas encore divisé le bénéfice par action/,
		{ timeout: 60_000 }
	);
	await asked.getByRole('button', { name: 'Annuler', exact: true }).click();
	await expect(asked).toHaveCount(0);
	await expect(confirm).toBeVisible();

	// The statements restated: the confirmation goes through, and the focus goes to what happened.
	restate();
	await confirm.click();
	await asked.getByRole('button', { name: 'Confirmer', exact: true }).click();
	const said = page.locator('[data-split="said"]');
	await expect(said).toHaveText(`Split 2:1 du ${shown} confirmé, CNF.SW.`, { timeout: 60_000 });
	await expect(said).toBeFocused();
	await expect(page.locator('[data-split="waiting"]')).toHaveCount(0);
	// E04-REQ-92, 95 — the estimates halved, the upside/downside the same.
	await expect(ratio).toHaveText(before!);
	await page.getByRole('button', { name: 'Modifier', exact: true }).click();
	await expect(page.getByLabel('Bénéfice par action estimé haut', { exact: true })).toHaveValue(
		/^6[.,]5$/
	);
	await expect(page.getByLabel('Bénéfice par action estimé bas', { exact: true })).toHaveValue(
		/^4[.,]25$/
	);
	await page.getByRole('button', { name: 'Terminer la modification' }).click();

	// E04-REQ-99 — the history names the split and the member, in both languages.
	await page.getByRole('button', { name: 'Historique', exact: true }).click();
	const history = page.getByRole('table', { name: 'Historique' });
	await expect(
		history.getByRole('row', {
			name: new RegExp(`Split 2:1 du ${shown.replaceAll('.', '\\.')} confirmé`)
		})
	).toContainText('Anna');
	await page.getByLabel('Langue').selectOption('en');
	const english = page.getByRole('table', { name: 'History' });
	await expect(
		english.getByRole('row', {
			name: new RegExp(`Split 2:1 of ${shown.replaceAll('.', '\\.')} confirmed`)
		})
	).toBeVisible();
	await page.getByLabel('Language').selectOption('fr');
});
