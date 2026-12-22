// Epic 5, story 5 — members record dividends with the tax withheld, fees and other income
// (E05-REQ-56 to 66). Anna (administrator, French) holds EXMPL.SW in « UBS CHF » from
// `portfolio.test.ts`; she records a buy dated before the dividend, a Swiss dividend with 35 %
// withheld typed by herself (the country CH and the amount settled proposed), a custody fee and a
// withholding refund linked to the dividend. The holding shows its net dividends, on a phone too,
// and Rosa (read-only, made by `portfolio.test.ts`) records nothing. Whatever fails on the way,
// the end cancels what the test recorded, so that the tests that follow find the portfolio as it
// was.
import { expect, test, type Page } from '@playwright/test';
import { expectSoundPage, failOnErrors, PASSWORD, signIn, speak } from './page';

const origin = () => ({ origin: process.env.STEADYINVEST_URL! });
const account = (page: Page, name: string) => page.locator(`[data-account="${name}"]`);
const entry = (page: Page, number: number) => page.locator(`[data-entry="${number}"]`);

/** The cents of an amount the page wrote, in any of the three number formats. */
async function cents(page: Page, name: string): Promise<bigint> {
	const text = (await account(page, name).locator('[data-cash]').textContent()) ?? '';
	const digits = text.replace(/[^\d-]/g, '');
	expect(digits, text).toMatch(/^-?\d{3,}$/);
	return BigInt(digits);
}

/** The number of the entry that the page just said it recorded. */
async function recorded(page: Page): Promise<number> {
	await expect(page.locator('[data-done]')).toHaveText(/^L'écriture \d+ est enregistrée\.$/);
	return Number(/\d+/.exec((await page.locator('[data-done]').textContent())!)![0]);
}

/** Cancel the entries, newest first; a failure here never hides the failure of the test. */
async function cancel(page: Page, numbers: number[]) {
	const answer = await page.request.get('/app/portfolio');
	if (!answer.ok()) return;
	const entries = (await answer.json()).entries as { id: string; number: number; reversed_by: unknown }[];
	for (const number of [...numbers].sort((a, b) => b - a)) {
		const line = entries.find((e) => e.number === number);
		if (!line || line.reversed_by) continue;
		const done = await page.request.post(`/app/portfolio/entries/${line.id}/cancellation`, {
			headers: origin(),
			data: { key: crypto.randomUUID(), reason: 'test' }
		});
		expect.soft(done.ok(), `cancellation of entry ${number}`).toBe(true);
	}
}

test('a member records a dividend with its tax withheld, a fee and a withholding refund', async ({ page, browser }) => {
	test.setTimeout(180_000);
	failOnErrors(page);
	await page.setViewportSize({ width: 1280, height: 900 });
	await page.goto('/');
	await signIn(page, 'Anna', PASSWORD);
	await speak(page, 'fr');
	await page.goto('/portfolio');
	await expect(page.getByRole('heading', { level: 1 })).toHaveText('Portefeuille');
	const mine: number[] = [];
	try {
		// A buy dated before the dividend: a dividend needs the security held before its pay date.
		await page.getByRole('button', { name: 'Achat', exact: true }).click();
		await page.getByLabel('Compte bancaire', { exact: true }).selectOption({ label: 'UBS CHF (CHF)' });
		await page.getByLabel('Date').fill('2026-01-05');
		await page.getByLabel('Titre', { exact: true }).fill('EXMPL.SW');
		await page.getByLabel('Quantité', { exact: true }).fill('10');
		await page.getByLabel('Cours en CHF', { exact: true }).fill('90');
		await page.getByLabel('Frais en CHF').fill('0');
		await expect(page.getByRole('textbox', { name: 'Montant réglé en CHF', exact: true })).toHaveValue(/^900[.,]00$/);
		await page.getByRole('button', { name: 'Enregistrer', exact: true }).click();
		mine.push(await recorded(page));
		const before = await cents(page, 'UBS CHF');

		// E05-REQ-56, 57, 58, 59 — the country of the exchange and the gross less the tax withheld
		// are proposed; the tax withheld is typed from the statement.
		await page.getByRole('button', { name: 'Dividende', exact: true }).click();
		await page.getByLabel('Compte bancaire', { exact: true }).selectOption({ label: 'UBS CHF (CHF)' });
		await page.getByLabel('Date', { exact: true }).fill('2026-02-10');
		await page.getByLabel('Titre', { exact: true }).fill('EXMPL.SW');
		await expect(page.locator('[data-security-of]')).toHaveText(/Example Foods SA, coté en CHF/);
		await expect(page.getByLabel("Pays qui a retenu l'impôt")).toHaveValue('CH');
		await expect(page.getByLabel('Monnaie du dividende')).toHaveValue('CHF');
		await page.getByLabel('Montant brut en CHF').fill('300');
		await page.getByLabel('Impôt retenu en CHF').fill('105');
		await page.getByLabel('Date ex-dividende (facultative)').fill('2026-02-06');
		await expect(page.getByRole('textbox', { name: 'Montant réglé en CHF', exact: true })).toHaveValue(/^195[.,]00$/);
		await expect(page.locator('[data-proposed]')).toContainText('le montant brut moins l\'impôt retenu');
		await expectSoundPage(page);
		await page.getByRole('button', { name: 'Enregistrer', exact: true }).click();
		const dividend = await recorded(page);
		mine.push(dividend);
		expect(await cents(page, 'UBS CHF')).toBe(before + 19_500n);
		await expect(entry(page, dividend).locator('[data-kind]')).toHaveText('Dividende');
		await expect(entry(page, dividend).locator('[data-trade]').first()).toHaveText(
			/^EXMPL\.SW : brut 300[.,]00 CHF, impôt retenu 105[.,]00 CHF \(CH\)$/
		);
		// E05-REQ-62, 63 — the holding keeps its quantity and shows its net dividends.
		const holding = page.locator('[data-holding="EXMPL.SW"]');
		await expect(holding.locator('[data-dividends]')).toHaveText(/^\s*195[.,]00 CHF\s*$/);

		// E05-REQ-64 — a custody fee, with what it is for.
		await page.getByRole('button', { name: 'Frais', exact: true }).click();
		await page.getByLabel('Compte bancaire', { exact: true }).selectOption({ label: 'UBS CHF (CHF)' });
		await page.getByLabel('Montant en CHF').fill('80');
		await page.getByLabel('Motif', { exact: true }).fill('frais de dépôt 2026');
		await page.getByRole('button', { name: 'Enregistrer', exact: true }).click();
		const fee = await recorded(page);
		mine.push(fee);
		expect(await cents(page, 'UBS CHF')).toBe(before + 19_500n - 8_000n);
		await expect(entry(page, fee).locator('[data-trade]')).toHaveText('frais de dépôt 2026');

		// E05-REQ-65, 66 — other income marked as a withholding refund, with its country and its
		// dividend.
		await page.getByRole('button', { name: 'Autre revenu', exact: true }).click();
		await page.getByLabel('Compte bancaire', { exact: true }).selectOption({ label: 'UBS CHF (CHF)' });
		await page.getByLabel('Montant en CHF').fill('45');
		await page.getByLabel('Motif', { exact: true }).fill("remboursement d'impôt");
		await page.getByLabel("Remboursement d'impôt à la source", { exact: true }).check();
		await page.getByLabel("Pays qui rembourse l'impôt").fill('CH');
		await page
			.getByLabel('Dividende remboursé (facultatif)')
			.selectOption({ label: `Écriture ${dividend} : EXMPL.SW, 10.02.2026` });
		await page.getByRole('button', { name: 'Enregistrer', exact: true }).click();
		const refund = await recorded(page);
		mine.push(refund);
		expect(await cents(page, 'UBS CHF')).toBe(before + 19_500n - 8_000n + 4_500n);
		await expect(entry(page, refund).locator('[data-trade]').nth(1)).toHaveText(
			`Remboursement d'impôt à la source (CH) de l'écriture ${dividend}`
		);
		await expect(holding.locator('[data-dividends]')).toHaveText(/^\s*195[.,]00 CHF\s*$/);

		// In English, the column says what it holds.
		await speak(page, 'en');
		await expect(page.getByRole('columnheader', { name: /^Net dividends/ })).toBeVisible();
		await speak(page, 'fr');

		// A phone reads the net dividends on the card, with no entry button.
		await page.setViewportSize({ width: 390, height: 844 });
		await expect(page.locator('[data-holding-card="EXMPL.SW"] [data-card-dividends]')).toHaveText(
			/^\s*Dividendes nets : 195[.,]00 CHF\s*$/
		);
		await expect(page.getByRole('button', { name: /^(Dividende|Frais|Autre revenu)$/ })).toHaveCount(0);
		await page.setViewportSize({ width: 1280, height: 900 });

		// A read-only member reads them, and records none.
		const rosa = await (await browser.newContext()).newPage();
		try {
			failOnErrors(rosa);
			await rosa.goto('/');
			await signIn(rosa, 'Rosa', PASSWORD);
			await speak(rosa, 'fr');
			await rosa.goto('/portfolio');
			await expect(rosa.locator('[data-holding="EXMPL.SW"] [data-dividends]')).toHaveText(/195[.,]00 CHF/);
			await expect(rosa.getByRole('button', { name: 'Dividende', exact: true })).toHaveCount(0);
		} finally {
			await rosa.context().close();
		}
	} finally {
		await cancel(page, mine).catch((e) => expect.soft(String(e)).toBe(''));
	}
});
