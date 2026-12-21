// Anna types five years into the empty study that `studies.test.ts` created, sees the proposed
// growth with its gap to the line, accepts it, types the other judgments and prices in each zone
// and outside the range, then checks every figure. The verdict bar stays in view, names zones and
// never advises; it is hatched and "Provisoire" until the study is validated. Her number format is
// `1 234,56` since `studies.test.ts`. A price 8 days old is checked by the services tests, which
// set the server's clock.
import { expect, test, type Page } from '@playwright/test';
import { expectSoundPage, failOnErrors, PASSWORD, signIn } from './page';

/** Do something that sends one change, and wait until the server answered and the page says so. */
async function saving(page: Page, action: () => Promise<void>) {
	const answered = page.waitForResponse((r) => /\/entries$/.test(r.url()));
	await action();
	expect((await answered).status()).toBe(200);
	await expect(page.getByText(/^Enregistré à \d\d:\d\d$/)).toBeVisible();
}

const KINDS = {
	sales: 'Ventes',
	eps: 'Bénéfice par action',
	high: 'Cours haut',
	low: 'Cours bas'
} as const;
const YEARS = [2020, 2021, 2022, 2023, 2024];
const FIGURES: Record<keyof typeof KINDS, string[]> = {
	sales: ['100', '110', '121', '133', '146'],
	// The last year far below the line (E03-REQ-76); typed first more than 50 % below the year
	// before, the one suspicious figure of the study (E03-REQ-129), then corrected to 3.
	eps: ['4', '4,4', '4,8', '5,3', '2,5'],
	high: ['80', '90', '95', '100', '110'],
	low: ['50', '55', '60', '65', '70']
};

async function typeCell(page: Page, kind: keyof typeof KINDS, year: number, value: string) {
	const name = `${KINDS[kind]} ${year}`;
	await page.getByRole('button', { name: new RegExp(`\\(${name}\\)$`) }).focus();
	await page.keyboard.press('Enter');
	await page.getByRole('textbox', { name, exact: true }).fill(value);
	await saving(page, () => page.keyboard.press('Enter'));
}

test('the proposed growth, the verdict bar in each zone, and a verdict provisional until checked', async ({
	page
}) => {
	failOnErrors(page);
	await page.goto('/');
	await signIn(page, 'Anna', PASSWORD);
	await page.getByRole('navigation').getByRole('link', { name: 'Études' }).click();
	await page.getByRole('link', { name: 'Example Hand AG' }).click();
	await expect(page.getByRole('heading', { level: 1 })).toHaveText('Example Hand AG');
	const bar = page.getByRole('region', { name: "Verdict de l'étude" });
	const zone = bar.locator('[data-position]');
	await expect(zone).toHaveText('Zone inconnue');
	await expect(bar).toContainText('Pas de cours');
	await expect(bar).toContainText('Hausse/baisse —');

	await page.getByRole('button', { name: 'Modifier' }).click();
	for (const year of YEARS) {
		await page.getByLabel('Année à ajouter', { exact: true }).fill(String(year));
		await page.getByRole('button', { name: 'Ajouter une année' }).click();
	}
	for (const kind of Object.keys(KINDS) as (keyof typeof KINDS)[]) {
		for (const [i, year] of YEARS.entries()) await typeCell(page, kind, year, FIGURES[kind][i]!);
	}

	// E03-REQ-128, 131 — the typed figures are trusted: of the figures, only the suspicious one
	// blocks; no "to review" item.
	const blockers = page.getByRole('list', { name: /^Avant de valider \(\d+\) :$/ });
	await expect(blockers.getByRole('button', { name: 'Chiffres suspects : 1' })).toBeVisible();
	await expect(blockers.getByRole('button', { name: /^Chiffres à revoir/ })).toHaveCount(0);
	await expect(page.locator('[data-suspicious-mark]')).toHaveCount(1);
	await expect(page.locator('#cell-2024-eps [data-suspicious-mark]')).toHaveText('!');
	await expect(page.locator('#cell-2024-eps')).toHaveAccessibleName(
		/\(Bénéfice par action 2024, saisi par un membre\) suspect : Bénéfice par action 2024 : −52,8 % depuis 2023$/
	);
	// E03-REQ-137 — N goes to the suspicious figure, from anywhere in the table.
	await page.locator('#cell-2020-sales').focus();
	await page.keyboard.press('n');
	await expect(page.locator('#cell-2024-eps')).toBeFocused();
	// E03-REQ-133 to 137 — the panel: the figure, why, its place, what to do; Escape closes it
	// and gives the focus back to its item.
	const item = blockers.getByRole('button', { name: 'Chiffres suspects : 1' });
	await item.click();
	await expect(item).toHaveAttribute('aria-expanded', 'true');
	const panel = page.getByRole('region', { name: 'Vérifier un chiffre suspect' });
	await expect(panel.getByRole('heading', { name: 'Vérifier un chiffre suspect' })).toBeFocused();
	await expect(panel.locator('[data-reason]')).toHaveText('Bénéfice par action 2024 : −52,8 % depuis 2023');
	await expect(panel.locator('[data-position]')).toHaveText('1 sur 1');
	await expect(panel.locator('[data-value]')).toHaveText('2,50 CHF');
	await expect(panel).toContainText('Comparez ce chiffre avec le rapport annuel');
	await expectSoundPage(page);
	await page.keyboard.press('Escape');
	await expect(panel).toHaveCount(0);
	await expect(item).toBeFocused();
	await expect(item).toHaveAttribute('aria-expanded', 'false');
	// « Corriger » opens the figure for typing in the table; Escape gives its value back.
	await item.click();
	await panel.getByRole('button', { name: 'Corriger' }).click();
	const field = page.getByRole('textbox', { name: 'Bénéfice par action 2024', exact: true });
	await expect(field).toBeFocused();
	await page.keyboard.press('Escape');
	await expect(field).toHaveCount(0);
	// A corrected value still more than 50 % below 2023 stays, and the panel says why.
	await panel.getByRole('button', { name: 'Corriger' }).click();
	await field.fill('2,4');
	await saving(page, () => page.keyboard.press('Enter'));
	await expect(panel.locator('[data-reason]')).toHaveText('Bénéfice par action 2024 : −54,7 % depuis 2023');
	await expect(panel.locator('[data-still]')).toHaveText(
		'Toujours inhabituel : confirmez-le avec « Exact » si la valeur est juste.'
	);
	// « Exact » checks it: none is left, the focus stays in the panel, nothing blocks for the figures.
	await saving(page, () => panel.getByRole('button', { name: 'Exact' }).click());
	await expect(panel.locator('[data-none-left]')).toHaveText('Il ne reste aucun chiffre suspect.');
	await expect(panel.locator('[data-none-left]')).toBeFocused();
	await expect(page.locator('#cell-2024-eps')).toHaveAccessibleName(/, validé\)$/);
	await expect(page.locator('[data-suspicious-mark]')).toHaveCount(0);
	await expect(blockers.getByRole('button', { name: /^Chiffres suspects/ })).toHaveCount(0);
	await panel.getByRole('button', { name: 'Fermer' }).click();
	await expect(panel).toHaveCount(0);
	// Set back to review and typed again, 3 (−43,4 %): a figure typed by hand, not suspicious.
	await page.locator('#cell-2024-eps').focus();
	await saving(page, () => page.keyboard.press(' '));
	await page.keyboard.press('Enter');
	await field.fill('3');
	await saving(page, () => page.keyboard.press('Enter'));
	await expect(page.locator('#cell-2024-eps')).toHaveAccessibleName(
		/^3,00 \(Bénéfice par action 2024, saisi par un membre\)$/
	);
	await expect(page.locator('[data-suspicious-mark]')).toHaveCount(0);

	// E03-REQ-136 — a missing figure between two years: « Exact » leaves its year out of the
	// lines. Then the year is taken back and the figure typed again, as the later tests expect.
	await page.locator('#cell-2022-sales').focus();
	await page.keyboard.press('Enter');
	const sales2022 = page.getByRole('textbox', { name: 'Ventes 2022', exact: true });
	await sales2022.fill('');
	await saving(page, () => page.keyboard.press('Enter'));
	const missingItem = blockers.getByRole('button', { name: 'Chiffres suspects : 1' });
	await missingItem.click();
	await expect(panel.locator('[data-reason]')).toHaveText('Ventes 2022 : manque entre 2021 et 2023');
	await expect(panel).toContainText("Ce chiffre manque.");
	await saving(page, () => panel.getByRole('button', { name: 'Exact' }).click());
	await expect(panel.locator('[data-none-left]')).toBeFocused();
	const leftOut = page.getByRole('checkbox', { name: 'Laisser 2022 de côté' });
	await expect(leftOut).toBeChecked();
	await panel.getByRole('button', { name: 'Fermer' }).click();
	await saving(page, () => leftOut.uncheck());
	await page.locator('#cell-2022-sales').focus();
	await page.keyboard.press('Enter');
	await sales2022.fill('121');
	await saving(page, () => page.keyboard.press('Enter'));
	await expect(page.locator('[data-suspicious-mark]')).toHaveCount(0);

	// E03-REQ-138, 141 — every typed figure says so, and the line at the top names them.
	await expect(page.locator('[data-typed-mark]')).toHaveCount(YEARS.length * 4);
	// Beyond five, the count and « Voir la liste » (review of PR #337).
	const summary = page.locator('[data-typed-summary]');
	await expect(summary.locator('summary')).toHaveText(/20 chiffres saisis à la main\.\s*Voir la liste/);
	await expect(summary.getByRole('button', { name: 'Ventes 2020 (Anna)' })).toBeHidden();
	await page.locator('#cell-2021-sales').hover();
	const tip = page.locator('[data-typed-tip]');
	await expect(tip).toBeVisible();
	await expect(tip).toHaveText(
		/^saisi à la main\. Saisi par Anna le \d\d\.\d\d\.\d{4} \d\d:\d\d\. Il n'y avait pas de valeur d'EODHD avant\.$/
	);
	// WCAG 1.4.13 — Escape closes it.
	await page.keyboard.press('Escape');
	await expect(tip).toHaveCount(0);
	await page.mouse.move(0, 0);
	await summary.locator('summary').click();
	await summary.getByRole('button', { name: 'Bénéfice par action 2024 (Anna)' }).click();
	await expect(page.locator('#cell-2024-eps')).toBeFocused();
	// A figure set to review keeps the verdict provisional until it is checked (E03-REQ-82).
	await page.locator('#cell-2020-high_price').focus();
	await saving(page, () => page.keyboard.press(' '));
	await saving(page, () => page.keyboard.press(' '));
	await expect(page.locator('#cell-2020-high_price')).toHaveAccessibleName(/, à revoir\)$/);

	// E03-REQ-68, 69, 76 — the proposal beside the empty growth, and the gap of the latest EPS.
	const growth = page.getByLabel('Croissance estimée du bénéfice par action, % par an', {
		exact: true
	});
	await expect(growth).toHaveValue('');
	const proposed = page.getByText(/^Proposé : \d+,\d % par an$/);
	await expect(proposed.first()).toBeVisible();
	await expect(page.getByText(/^Dernier bénéfice par action \d+,\d % sous la droite$/)).toBeVisible();
	await expectSoundPage(page);

	// E03-REQ-72 — Accept makes it Anna's judgment.
	await saving(page, () =>
		page
			.getByRole('button', {
				name: 'Accepter la valeur proposée : Croissance estimée du bénéfice par action, % par an'
			})
			.click()
	);
	await expect(growth).toHaveValue(/^-?\d+,\d$/);
	await page.getByRole('button', { name: 'Détails de Croissance estimée du bénéfice par action, % par an' }).click();
	await expect(
		page
			.getByRole('region', { name: 'Détails de Croissance estimée du bénéfice par action, % par an' })
			.getByText('Anna', { exact: true })
	).toBeVisible();

	// A range from 50 to 200: zones up to 87,50, 162,50 and 200.
	for (const [label, value] of [
		['C/B moyen haut', '20'],
		['C/B moyen bas', '10'],
		['Bénéfice par action estimé haut', '10'],
		['Bénéfice par action estimé bas', '5']
	] as const) {
		await page.getByLabel(label, { exact: true }).fill(value);
		await saving(page, () => page.keyboard.press('Tab'));
	}

	// E03-REQ-77 to 81 — the price in each zone and outside the range.
	const live = page.locator('#verdict-announced');
	for (const [price, position, ratio] of [
		['60', "Zone d'achat", '14,0'],
		['100', 'Zone de conservation', '2,0'],
		['180', 'Zone de vente', '0,2'],
		['50', "Zone d'achat", '∞'],
		['40', 'Prévision à revoir', '—'],
		['250', 'Au-dessus du prix haut prévu', null]
	] as const) {
		await page.getByLabel('Saisir le cours').fill(price);
		await saving(page, () => page.keyboard.press('Enter'));
		await expect(zone).toHaveText(position);
		await expect(bar).toContainText(new RegExp(`Cours ${price},00 CHF du \\d\\d\\.\\d\\d\\.\\d{4}`));
		if (ratio) await expect(bar).toContainText(`Hausse/baisse ${ratio}`);
		await expect(bar).toContainText(/Rendement prévu .+ par an/);
		// Said once to screen readers, politely.
		await expect(live).toContainText(position);
		// E03-REQ-82 — a figure to review: hatched, "Provisoire" in text with the date of its data.
		await expect(zone).toHaveAttribute('data-integrity', 'provisional');
		await expect(bar).toContainText(/Provisoire · données du \d\d\.\d\d\.\d{4} · chiffres non vérifiés/);
	}
	// E03-REQ-79, 80 — no zone colour outside the range; above the high, a signal by its shape.
	await expect(zone).toHaveClass(/signal/);
	await expect(zone).not.toHaveClass(/full/);
	await page.getByLabel('Saisir le cours').fill('100');
	await saving(page, () => page.keyboard.press('Enter'));

	// The figure to review of the hand-made case is checked: the inputs are full.
	await page.locator('#cell-2020-high_price').focus();
	await saving(page, () => page.keyboard.press(' '));
	await expect(page.locator('#cell-2020-high_price')).toHaveAccessibleName(/, validé\)$/);

	// The inputs are full, but a draft stays hatched until it is validated (E03-REQ-82, screens §4).
	await expect(zone).toHaveAttribute('data-integrity', 'full');
	await expect(zone).toHaveClass(/hatched/);
	await expect(zone).not.toHaveClass(/full/);
	await expect(bar).toContainText(/Provisoire · données du \d\d\.\d\d\.\d{4} · non validée/);
	await expectSoundPage(page);

	// E03-REQ-78 — a zone is a name, never advice, in either language.
	await expect(bar).not.toContainText(/\b(achetez|acheter|vendez|vendre|conservez|conserver)\b/i);
	// E03-REQ-77 — the bar stays in view while the study scrolls.
	await page.getByRole('heading', { name: /Potentiel à 5 ans/ }).scrollIntoViewIfNeeded();
	await expect(bar).toBeInViewport();

	await page.getByRole('button', { name: 'Terminer la modification' }).click();
	await expect(zone).toHaveText('Zone de conservation');
});
