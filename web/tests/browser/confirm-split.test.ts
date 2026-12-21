// A member confirms a split and the study moves to the new shares (epic 4, story 8). CNF.SW of the
// stand-in, constructed for this test as a copy of RVW.SW, has 100 shares and a 2:1 split of
// 01.06.2020 in its first split feed: history, in use. Anna studies it and types her estimated
// earnings per share. The test then serves a 2:1 split dated today in universal time
// (`EODHD_ANSWERS`, a copy of `docker/eodhd-stand-in`), listed after the first feed: a run makes it
// wait. Iris (read-only, created by `shared.test.ts`) has no Confirm button, nor has a phone. The
// provider then lists neither split: Anna keeps the old one, which moves nothing ("Maintenir"),
// and confirms today's, which rescales ("Confirmer", the provider no longer listing it). The
// question shows each value before and after in her number format (set by the test); it is
// refused while other earnings of 2024 wait beside the study, and leads to their review, where Anna
// declines them; then while the provider has not restated its figures, while it misses a figure that the study uses,
// and while Gina (studies, created by `shared.test.ts`) edits the study. Once the statements are
// restated and Gina has finished, Anna confirms: the focus goes to what happened, her estimates are
// halved, the upside/downside stays the same, and the history names the split and Anna in both
// languages (E04-REQ-84 to 88, 92, 95, 96, 99; review of #335).
// The study of CNF.SW stays, as every study does: no later test reads it. The stand-in serves the
// first statements and its first split feed again, CNF.SW leaves the watchlist, Iris's and Gina's
// browsers close, the locks end and Anna reads French after the test, whether it passed or not.
import { readFileSync, writeFileSync } from 'node:fs';
import { expect, test, type BrowserContext, type Page } from '@playwright/test';
import { expectSoundPage, failOnErrors, openAdministration, PASSWORD, signIn } from './page';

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
/** The split of the first feed: history, in use. */
const history = { date: '2020-06-01', split: '2.000000/1.000000' };

/** The statements of CNF.SW restated for a 2:1 split: twice the shares, the same amounts. Without
 * the balance sheet of 2025 when asked: the shares, and so the figures per share of 2025, are
 * missing. */
function restate(without2025 = false) {
	const file = statementsFile();
	if (served === '') served = readFileSync(file, 'utf8');
	const company = JSON.parse(served);
	const balance = company.Financials.Balance_Sheet.yearly;
	for (const year of Object.values(balance) as { commonStockSharesOutstanding: string }[])
		year.commonStockSharesOutstanding = '200';
	if (without2025) delete balance['2025-12-31'];
	writeFileSync(file, JSON.stringify(company, null, 1));
}

/** The statements of CNF.SW on the old shares, with other earnings for 2024: a value that waits
 * beside a per-share figure of the study. */
function revise2024() {
	const file = statementsFile();
	if (served === '') served = readFileSync(file, 'utf8');
	const company = JSON.parse(served);
	company.Financials.Income_Statement.yearly['2024-12-31'].netIncome = '990';
	writeFileSync(file, JSON.stringify(company, null, 1));
}

async function statementsAtEveryUpdate(page: Page, daily: boolean) {
	await openAdministration(page, 'Fournisseur de données');
	await page
		.getByLabel('Lire les comptes')
		.selectOption(daily ? 'À chaque mise à jour' : 'Une fois par semaine');
	await page.getByRole('button', { name: 'Enregistrer la fréquence' }).click();
	await expect(page.getByText(/^La fréquence est enregistrée\./)).toBeVisible();
}

let study = '';
/** The browsers of Iris and Gina, closed after the test whatever happened. */
let others: BrowserContext[] = [];
/** Anna's number format before the test, saved again after it. */
let formatBefore = '';

/** Anna's number format, saved from "Mon compte"; the format it replaces. */
async function saveFormat(page: Page, chosen: { label: string } | string): Promise<string> {
	await page.getByRole('link', { name: 'Mon compte' }).click();
	const select = page.getByLabel('Format des nombres');
	const before = await select.inputValue();
	await select.selectOption(chosen);
	await page.getByRole('button', { name: 'Enregistrer le format des nombres' }).click();
	await expect(page.getByText('Les nombres suivent désormais ce format.')).toBeVisible();
	return before;
}

async function signedIn(context: BrowserContext, name: string): Promise<Page> {
	const page = await context.newPage();
	failOnErrors(page);
	await page.goto('/');
	await signIn(page, name, PASSWORD);
	await expect(page.getByRole('navigation')).toBeVisible();
	return page;
}

// Whatever happened, the later tests meet what they met before.
test.afterEach(async ({ browser }) => {
	for (const context of others) {
		// A lock that Gina left ends with her editing.
		const page = context.pages()[0];
		const finish = page?.getByRole('button', { name: /^(Terminer la modification|Finish editing)$/ });
		if (finish && (await finish.count()) > 0) await finish.click().catch(() => {});
		await context.close();
	}
	others = [];
	if (served !== '') writeFileSync(statementsFile(), served);
	served = '';
	if (process.env.EODHD_ANSWERS) serveSplits([]);
	const page = await browser.newPage();
	await page.goto('/');
	await signIn(page, 'Anna', PASSWORD);
	await page.getByLabel(/^(Langue|Language)$/).selectOption('fr');
	await expect(page.getByLabel('Langue')).toBeVisible();
	if (formatBefore !== '') await saveFormat(page, formatBefore);
	formatBefore = '';
	await statementsAtEveryUpdate(page, false);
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

test('a member keeps a split, confirms another and the study moves to the new shares', async ({
	page,
	browser
}) => {
	// Five fetches, three runs and a few entries; the cleanup after the test shares this time.
	test.setTimeout(420_000);
	failOnErrors(page);
	await page.goto('/');
	await signIn(page, 'Anna', PASSWORD);
	await page.getByLabel(/^(Langue|Language)$/).selectOption('fr');
	const menu = page.getByRole('navigation');
	// Whatever the earlier tests left: a space between thousands, a decimal comma.
	formatBefore = await saveFormat(page, { label: '1\u00a0234,56' });
	const run = async () => {
		await menu.getByRole('link', { name: 'Liste de suivi' }).click();
		await page.getByRole('button', { name: 'Mettre à jour CNF.SW' }).click();
		await expect(page.getByText('CNF.SW est mis à jour.')).toBeVisible({ timeout: 60_000 });
		await page.goto(study);
	};

	// The first split feed lists a split before the first figure: history, in use.
	serveSplits([history]);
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

	// The judgments that the verdict uses, two of them per share, in Anna's number format.
	await page.getByRole('button', { name: 'Modifier', exact: true }).click();
	for (const [label, value] of [
		['C/B moyen haut', '20'],
		['C/B moyen bas', '10'],
		['Bénéfice par action estimé haut', '13'],
		['Bénéfice par action estimé bas', '8,5']
	]) {
		await page.getByLabel(label!, { exact: true }).fill(value!);
		const answered = page.waitForResponse((r) => /\/entries$/.test(r.url()));
		await page.keyboard.press('Tab');
		expect((await answered).status()).toBe(200);
	}
	await page.getByRole('button', { name: 'Terminer la modification' }).click();
	const ratio = page.locator('#study-verdict').getByText(/^Hausse\/baisse /);

	// Other earnings for 2024, on the old shares, wait beside the study: a run brings them.
	await statementsAtEveryUpdate(page, true);
	revise2024();
	await run();
	await expect(page.locator('[data-new-data-band]')).toBeVisible({ timeout: 30_000 });

	// A 2:1 split dated today in universal time, listed after the first feed: a run makes it wait.
	// The price of the last session, before it, reads on the new shares once it is confirmed.
	const today = new Date().toISOString().slice(0, 10);
	const [year, month, day] = today.split('-');
	const shown = `${day}.${month}.${year}`;
	serveSplits([history, { date: today, split: '2.000000/1.000000' }]);
	await run();
	const confirm = page.getByRole('button', {
		name: `Confirmer le split 2:1 du ${shown}, CNF.SW`
	});
	await expect(confirm).toBeVisible();
	// The verdict before the split, with the price of the run (a later session than the fetch's).
	const before = await ratio.textContent();

	// A read-only member, and a phone, decide nothing.
	const irisContext = await browser.newContext();
	others.push(irisContext);
	const iris = await signedIn(irisContext, 'Iris');
	await iris.goto(study);
	await expect(iris.locator('[data-split="waiting"]')).toBeVisible();
	await expect(iris.getByRole('button', { name: /split/i })).toHaveCount(0);
	await page.setViewportSize({ width: 390, height: 900 });
	await expect(page.locator('[data-split="waiting"]')).toBeVisible();
	await expect(confirm).toHaveCount(0);
	await page.setViewportSize({ width: 1280, height: 900 });

	// The provider lists neither split any more. The old one, in use, is kept: nothing moves.
	serveSplits([]);
	await run();
	const keep = page.getByRole('button', { name: 'Maintenir le split 2:1 du 01.06.2020, CNF.SW' });
	await keep.click();
	const keeping = page.getByRole('dialog', {
		name: 'Maintenir le split 2:1 du 01.06.2020, CNF.SW ?'
	});
	await expect(keeping).toContainText('Le maintenir ne change aucune valeur');
	await expect(keeping).toContainText('Le maintien est définitif');
	await expect(keeping.locator('[data-split="values"]')).toHaveCount(0);
	await keeping.getByRole('button', { name: 'Maintenir', exact: true }).click();
	const said = page.locator('[data-split="said"]');
	await expect(said).toHaveText('Split 2:1 du 01.06.2020 maintenu, CNF.SW.');
	await expect(said).toBeFocused();
	await expect(ratio).toHaveText(before!);

	// Today's, no longer listed and not in use, rescales: "Confirmer", which says so. The question
	// shows each value per share before and after, in Anna's number format. The value that waits
	// beside the EPS of 2024 is reviewed first: the question leads to it, and Anna declines it.
	await confirm.click();
	const first = page.getByRole('dialog', {
		name: `Confirmer le split 2:1 du ${shown}, CNF.SW ?`
	});
	await first.getByRole('button', { name: 'Confirmer', exact: true }).click();
	await expect(first.getByRole('alert')).toContainText(
		"Examinez d'abord les nouvelles données de cette étude, puis confirmez le split."
	);
	await first.getByRole('button', { name: 'Examiner les nouvelles données' }).click();
	await expect(first).toHaveCount(0);
	const review = page.locator('#new-data-review');
	await expect(review).toBeFocused();
	await expect(review).toHaveAttribute('aria-expanded', 'true');
	await page.getByRole('button', { name: 'Modifier', exact: true }).click();
	const decline = page.getByRole('button', { name: 'Écarter Bénéfice par action 2024' });
	const declined = page.waitForResponse((r) => /\/entries$/.test(r.url()));
	await decline.click();
	expect((await declined).status()).toBe(200);
	await page.getByRole('button', { name: 'Terminer la modification' }).click();
	await confirm.click();
	const asked = page.getByRole('dialog', {
		name: `Confirmer le split 2:1 du ${shown}, CNF.SW ?`
	});
	await expect(asked).toContainText('Le fournisseur ne liste plus ce split');
	const values = asked.locator('[data-split="values"]');
	for (const [name, was, now] of [
		['Bénéfice par action estimé haut', '13', '6,5'],
		['Bénéfice par action estimé bas', '8,5', '4,25']
	]) {
		const cells = values.getByRole('row', { name: new RegExp(`^${name}`) }).getByRole('cell');
		await expect(cells).toHaveText([was!, now!]);
	}
	await expect(asked).toContainText('Une confirmation est définitive');
	await expectSoundPage(page);

	// E04-REQ-88 — the provider has not divided its figures yet: refused in the question.
	const yes = asked.getByRole('button', { name: 'Confirmer', exact: true });
	const alert = asked.getByRole('alert');
	await yes.click();
	await expect(alert).toHaveText(/^Le fournisseur n'a pas encore divisé le bénéfice par action/, {
		timeout: 60_000
	});
	// A figure in use that the answer misses: refused, with what to do.
	restate(true);
	await yes.click();
	await expect(alert).toHaveText(/^Le fournisseur ne donne plus .* 2025, .*saisissez ce chiffre/, {
		timeout: 60_000
	});
	// E04-REQ-96 — Gina edits the study: refused, she is named, with what to do.
	restate();
	const ginaContext = await browser.newContext();
	others.push(ginaContext);
	const gina = await signedIn(ginaContext, 'Gina');
	await gina.goto(study);
	await gina.getByRole('button', { name: /^(Modifier|Edit)$/ }).click();
	await expect(gina.getByRole('button', { name: /^(Terminer la modification|Finish editing)$/ })).toBeVisible();
	await yes.click();
	await expect(alert).toHaveText(
		'Gina modifie cette étude. Attendez que Gina ait terminé, puis confirmez le split.',
		{ timeout: 60_000 }
	);
	await expect(page.locator('[data-split="unlisted"]')).toHaveCount(1);
	await gina.getByRole('button', { name: /^(Terminer la modification|Finish editing)$/ }).click();
	await expect(gina.getByRole('button', { name: /^(Modifier|Edit)$/ })).toBeVisible();

	// Restated, and nobody edits: the confirmation goes through, the focus goes to what happened.
	await yes.click();
	await expect(said).toHaveText(`Split 2:1 du ${shown} confirmé, CNF.SW.`, { timeout: 60_000 });
	await expect(said).toBeFocused();
	await expect(page.locator('[data-split="waiting"], [data-split="unlisted"]')).toHaveCount(0);
	// E04-REQ-92, 95 — the estimates halved, the upside/downside the same.
	await expect(ratio).toHaveText(before!);
	await page.getByRole('button', { name: 'Modifier', exact: true }).click();
	await expect(page.getByLabel('Bénéfice par action estimé haut', { exact: true })).toHaveValue(
		'6,5'
	);
	await expect(page.getByLabel('Bénéfice par action estimé bas', { exact: true })).toHaveValue(
		'4,25'
	);
	await page.getByRole('button', { name: 'Terminer la modification' }).click();

	// E04-REQ-99 — the history names the split and the member, in both languages.
	const escaped = shown.replaceAll('.', '\\.');
	await page.getByRole('button', { name: 'Historique', exact: true }).click();
	const table = page.getByRole('table', { name: 'Historique' });
	await expect(
		table.getByRole('row', { name: new RegExp(`Split 2:1 du ${escaped} confirmé`) })
	).toContainText('Anna');
	await page.getByLabel('Langue').selectOption('en');
	const english = page.getByRole('table', { name: 'History' });
	await expect(
		english.getByRole('row', { name: new RegExp(`Split 2:1 of ${escaped} confirmed`) })
	).toBeVisible();
	await page.getByLabel('Language').selectOption('fr');
});
