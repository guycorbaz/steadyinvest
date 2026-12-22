// Epic 5, story 6 — members set a trailing stop on a holding, labelled as the club's rule
// (E05-REQ-67 to 77). Anna (administrator, French) holds EXMPL.SW in « UBS CHF » from
// `portfolio.test.ts`; its latest close comes from the stand-in's update. She sets a stop of 15 %,
// reads its level, its distance of 15.0 % from the close (the close is the highest since today)
// and the club-rule label, changes it to 10 %, sees that 20 % would lower the level, and removes
// it; each setting, change and removal is an entry with its author. A phone reads the stop; Rosa
// (read-only) reads it and has no button. A stop is never cancelled: the end removes the one that
// stands, so that the portfolio holds no stop after the test. No portfolio test runs after this one.
import { expect, test, type Page } from '@playwright/test';
import { expectSoundPage, failOnErrors, PASSWORD, signIn, speak } from './page';

const entry = (page: Page, number: number) => page.locator(`[data-entry="${number}"]`);
const holding = (page: Page) => page.locator('[data-holding="EXMPL.SW"]');
const line = (page: Page, name: string) => holding(page).locator(`[data-stop-line="${name}"]`);

/** The number of the entry that the page just said it recorded. */
async function recorded(page: Page, said: RegExp): Promise<number> {
	await expect(page.locator('[data-done]')).toHaveText(said);
	return Number(/\d+/.exec((await page.locator('[data-done]').textContent())!)![0]);
}

/** Remove the stop of EXMPL.SW if one stands; a failure here never hides the failure of the test. */
async function removeStanding(page: Page) {
	const answer = await page.request.get('/app/portfolio');
	if (!answer.ok()) return;
	const holdings = (await answer.json()).holdings as { symbol: string; stop: unknown }[];
	if (!holdings.some((h) => h.symbol === 'EXMPL.SW' && h.stop)) return;
	const done = await page.request.post('/app/portfolio/stops/removal', {
		headers: { origin: process.env.STEADYINVEST_URL! },
		data: { key: crypto.randomUUID(), security: 'EXMPL.SW' }
	});
	expect.soft(done.ok(), 'removal of the stop').toBe(true);
}

test('a member sets, changes and removes a trailing stop, the club’s rule', async ({ page, browser }) => {
	test.setTimeout(180_000);
	failOnErrors(page);
	await page.setViewportSize({ width: 1280, height: 900 });
	await page.goto('/');
	await signIn(page, 'Anna', PASSWORD);
	await speak(page, 'fr');
	await page.goto('/portfolio');
	await expect(page.getByRole('heading', { level: 1 })).toHaveText('Portefeuille');
	try {
		await expect(holding(page).locator('[data-stop]')).toContainText('—');

		// E05-REQ-67, 68 — a percentage that is no percentage is refused; 15 % is recorded.
		await page.getByRole('button', { name: 'Poser un seuil sur EXMPL.SW', exact: true }).click();
		await expect(page.locator('#form-title')).toHaveText('Seuil suiveur de EXMPL.SW');
		await expect(page.locator('[data-stop-rule-form]')).toHaveText('Règle du club, hors méthode NAIC');
		const percentage = page.getByLabel('Pourcentage sous la plus haute clôture', { exact: true });
		await percentage.fill('100');
		await page.getByRole('button', { name: 'Enregistrer', exact: true }).click();
		await expect(page.locator('[data-refusal]')).toHaveText(
			'Saisissez un pourcentage de plus de 0 et de moins de 100, avec 2 décimales au plus.'
		);
		await percentage.fill('15');
		await expect(page.locator('[data-stop-preview]')).toContainText('Avec 15 % : niveau');
		await expectSoundPage(page);
		await page.getByRole('button', { name: 'Enregistrer', exact: true }).click();
		const set = await recorded(page, /^L'écriture \d+ est enregistrée : le seuil suiveur de EXMPL\.SW est de 15 %\.$/);

		// E05-REQ-69, 74, 76 — the level from the highest close since today, the distance from the
		// latest close, the fall to the stop in CHF and the club-rule label.
		await expect(line(page, 'stop-percentage')).toHaveText('15 % sous la plus haute clôture');
		await expect(line(page, 'stop-level')).toHaveText(/^Niveau [\d’' \u202f\u00a0.,]+[.,]\d{2,4} CHF$/);
		await expect(line(page, 'stop-distance')).toHaveText(/^Écart depuis la dernière clôture : 15[.,]0 %$/);
		await expect(line(page, 'stop-fall')).toHaveText(/^Baisse jusqu'au seuil : [\d’' ,.\u202f\u00a0]+ CHF$/);
		await expect(line(page, 'stop-rule')).toHaveText('Règle du club, hors méthode NAIC');
		await expect(line(page, 'stop-reached')).toHaveCount(0);
		// E05-REQ-77 — the setting in the entries list, with its author.
		await expect(entry(page, set).locator('[data-kind]')).toHaveText('Seuil suiveur');
		await expect(entry(page, set).locator('[data-amount]')).toHaveText('EXMPL.SW : posé à 15 %');
		await expect(entry(page, set).locator('[data-recorded]')).toContainText('Anna');
		await expect(entry(page, set).getByRole('button', { name: /^Annuler/ })).toHaveCount(0);

		// E05-REQ-71 — 10 %: the highest close stays, the level rises; the form says that 20 %
		// would lower it.
		await page.getByRole('button', { name: 'Modifier le seuil de EXMPL.SW', exact: true }).click();
		await expect(page.locator('[data-stop-now]')).toContainText('Actuellement : 15 %');
		await percentage.fill('10');
		await expect(page.locator('[data-stop-preview]')).toContainText('Avec 10 % : niveau');
		await expect(page.locator('[data-stop-lowers]')).toHaveCount(0);
		await page.getByRole('button', { name: 'Enregistrer', exact: true }).click();
		const changed = await recorded(page, /^L'écriture \d+ est enregistrée : le seuil suiveur de EXMPL\.SW est de 10 %\.$/);
		await expect(line(page, 'stop-distance')).toHaveText(/^Écart depuis la dernière clôture : 10[.,]0 %$/);
		await expect(entry(page, changed).locator('[data-amount]')).toHaveText('EXMPL.SW : porté à 10 %');
		await page.getByRole('button', { name: 'Modifier le seuil de EXMPL.SW', exact: true }).click();
		await percentage.fill('20');
		await expect(page.locator('[data-stop-lowers]')).toHaveText(
			/^Un pourcentage plus large abaisse le niveau : de .+ CHF à .+ CHF\. La plus haute clôture reste la même\.$/
		);
		await page.getByRole('button', { name: 'Fermer', exact: true }).click();

		// In English, the column and the label say what they hold.
		await speak(page, 'en');
		await expect(page.getByRole('columnheader', { name: /^Trailing stop/ })).toBeVisible();
		await expect(line(page, 'stop-rule')).toHaveText('Club rule, not part of the NAIC method');
		await speak(page, 'fr');

		// A phone reads the stop on the card, with no button.
		await page.setViewportSize({ width: 390, height: 844 });
		const card = page.locator('[data-holding-card="EXMPL.SW"] [data-card-stop]');
		await expect(card.locator('[data-stop-line="stop-percentage"]')).toHaveText('10 % sous la plus haute clôture');
		await expect(card.locator('[data-stop-line="stop-rule"]')).toHaveText('Règle du club, hors méthode NAIC');
		await expect(page.getByRole('button', { name: /^(Poser un|Modifier le) seuil (sur|de) / })).toHaveCount(0);
		await page.setViewportSize({ width: 1280, height: 900 });

		// E05-REQ-23 — a read-only member reads the stop and has no button.
		const rosa = await (await browser.newContext()).newPage();
		try {
			failOnErrors(rosa);
			await rosa.goto('/');
			await signIn(rosa, 'Rosa', PASSWORD);
			await speak(rosa, 'fr');
			await rosa.goto('/portfolio');
			await expect(line(rosa, 'stop-percentage')).toHaveText('10 % sous la plus haute clôture');
			await expect(rosa.getByRole('button', { name: /^(Poser un|Modifier le) seuil (sur|de) / })).toHaveCount(0);
		} finally {
			await rosa.context().close();
		}

		// E05-REQ-72, 77 — the removal, listed with its author; no stop shows.
		page.once('dialog', (d) => void d.accept());
		await page.getByRole('button', { name: 'Modifier le seuil de EXMPL.SW', exact: true }).click();
		await page.getByRole('button', { name: 'Retirer le seuil', exact: true }).click();
		const removed = await recorded(page, /^L'écriture \d+ est enregistrée : le seuil suiveur de EXMPL\.SW est retiré\.$/);
		await expect(entry(page, removed).locator('[data-kind]')).toHaveText('Seuil suiveur retiré');
		await expect(entry(page, removed).locator('[data-amount]')).toHaveText('EXMPL.SW : retiré');
		await expect(entry(page, removed).locator('[data-recorded]')).toContainText('Anna');
		await expect(holding(page).locator('[data-stop-line]')).toHaveCount(0);
		await expect(
			page.getByRole('button', { name: 'Poser un seuil sur EXMPL.SW', exact: true })
		).toBeVisible();
	} finally {
		await removeStanding(page).catch((e) => expect.soft(String(e)).toBe(''));
	}
});
