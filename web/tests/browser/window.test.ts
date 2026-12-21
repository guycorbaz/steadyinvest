// E03-REQ-123 to 125 — a study shows its last ten fiscal years, from the first year with sales or
// earnings per share: TENY.SW, constructed for the stand-in, has prices from 2005 and statements
// from 2010 to 2024, nothing in 2021. Its study shows 2015 to 2024, 2021 as a row of missing figures,
// and suspicious figures beside that gap; Anna (studies level, French) creates it.
import { expect, test } from '@playwright/test';
import { expectSoundPage, failOnErrors, PASSWORD, signIn } from './page';

test('a study shows its last ten fiscal years, a gap year as a row', async ({ page }) => {
	failOnErrors(page);
	await page.setViewportSize({ width: 1280, height: 900 });
	await page.goto('/');
	await signIn(page, 'Anna', PASSWORD);
	await page.getByRole('navigation').getByRole('link', { name: 'Études' }).click();
	await page.getByRole('link', { name: 'Nouvelle étude' }).click();
	const fromFetch = page.getByRole('region', { name: "À partir des données d'EODHD" });
	await fromFetch.getByLabel('Symbole avec le suffixe de sa bourse').fill('TENY.SW');
	await fromFetch.getByRole('button', { name: 'Chercher la société' }).click();
	await fromFetch.getByRole('button', { name: "Créer l'étude" }).click({ timeout: 30_000 });
	await expect(page.getByRole('heading', { level: 1 })).toHaveText('Ten Years Example SA');

	const table = page.locator('table', { has: page.locator('#cell-2024-sales') });
	const years = table.locator('tbody th[scope="row"]');
	await expect(years).toHaveText([
		'2015', '2016', '2017', '2018', '2019', '2020', '2021', '2022', '2023', '2024'
	]);
	// Nothing before the window: neither the prices of 2005 nor the statements of 2010.
	await expect(page.locator('#cell-2014-sales, #cell-2010-sales, #cell-2005-high_price')).toHaveCount(0);
	// 2021: a row of missing figures, nothing to read in it.
	await expect(page.locator('[id^="cell-2021-"]')).toHaveCount(0);
	await expect(page.locator('#cell-2020-high_price')).toBeVisible();
	await expectSoundPage(page);

	// Editing: the gap is suspicious, beside the figures of 2020 and 2022.
	await page.getByRole('button', { name: 'Modifier' }).click();
	const blockers = page.getByRole('list', { name: /^Avant de valider \(\d+\) :$/ });
	await expect(blockers.getByRole('button', { name: 'Chiffres suspects : 2' })).toBeVisible();
	await expect(page.locator('#cell-2021-sales [data-suspicious-mark]')).toHaveText('!');
	// Review pass 2 — « Ajouter une année » offers no year before the ten years, and says why
	// beside its button; a year inside them is offered.
	const addYear = page.getByRole('button', { name: 'Ajouter une année' });
	await page.getByLabel('Année à ajouter', { exact: true }).fill('2012');
	await expect(addYear).toHaveAttribute('aria-disabled', 'true');
	await expect(addYear).toHaveAccessibleDescription(
		'Seules les dix dernières années fiscales sont étudiées ; cette année les précède.'
	);
	// Playwright waits for an aria-disabled button to be enabled: the choice is sent as a click.
	await addYear.dispatchEvent('click');
	await expect(page.locator('#cell-2012-sales')).toHaveCount(0);
	await page.getByLabel('Année à ajouter', { exact: true }).fill('2016');
	await expect(addYear).not.toHaveAttribute('aria-disabled', 'true');
	await page.getByLabel('Année à ajouter', { exact: true }).fill('');
	await page.getByRole('button', { name: 'Terminer la modification' }).click();
});
