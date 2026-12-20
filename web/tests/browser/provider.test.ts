// Anna saves the EODHD key, which the page never shows again. No test asks EODHD anything: the
// only fetch is tried before the key is saved.
import { expect, test } from '@playwright/test';
import { expectSoundPage, failOnErrors, openAdministration, PASSWORD, signIn } from './page';

const key = process.env.PROVIDER_KEY!;

test('an administrator saves the provider key and never sees it again', async ({ page }) => {
	failOnErrors(page);
	await page.goto('/');
	await signIn(page, 'Anna', PASSWORD);

	await page.getByRole('link', { name: 'Liste de suivi' }).click();
	await expect(page.getByRole('heading', { level: 1 })).toHaveText('Liste de suivi');
	await expect(page.getByText("Aucun titre n'est encore dans la liste de suivi.")).toBeVisible();
	const ticker = page.getByLabel('Symbole avec le suffixe de sa bourse');
	await ticker.fill('NESN.SW');
	await page.getByRole('button', { name: 'Chercher la société' }).click();
	await expect(page.getByText(/^Aucune clé EODHD n'est enregistrée\./)).toBeVisible();
	await expect(ticker).toHaveValue('NESN.SW');
	await expectSoundPage(page);

	await openAdministration(page, 'Fournisseur de données');
	await expect(page.getByRole('heading', { level: 1 })).toHaveText('Fournisseur de données');
	await expect(page.getByText("Aucune clé n'est encore enregistrée.")).toBeVisible();
	await page.getByLabel('Clé EODHD').fill(key);
	await page.getByRole('button', { name: 'Enregistrer la clé' }).click();
	await expect(page.getByText('La clé est enregistrée.')).toBeVisible();
	await expect(page.getByText(/^Une clé est enregistrée\./)).toBeVisible();
	await expect(page.getByLabel('Clé EODHD')).toHaveValue('');
	await expectSoundPage(page);

	await page.reload();
	await expect(page.getByText(/^Une clé est enregistrée\./)).toBeVisible();
	expect(await page.content()).not.toContain(key);

	// The first update, before any security: it ends at once. `updates.test.ts` reads it again.
	await expect(page.getByText("Il n'y a encore aucune mise à jour.")).toBeVisible();
	await page.getByRole('button', { name: 'Mettre à jour maintenant' }).click();
	await expect(
		page.getByText(
			'La mise à jour est terminée. Titres mis à jour : 0 ; non mis à jour : 0.'
		)
	).toBeVisible({ timeout: 30_000 });
	await expect(page.getByRole('row')).toHaveCount(2);
});
