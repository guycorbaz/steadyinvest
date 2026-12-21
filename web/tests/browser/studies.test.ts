// Anna creates a study from a fetch and an empty one, reads the form, folds a section that stays
// folded after signing out, changes her number format and refreshes the price. The server asks a
// stand-in for EODHD (`docker/eodhd-stand-in`), never the real service.
import { readFileSync } from 'node:fs';
import { expect, test, type Page } from '@playwright/test';
import { expectSoundPage, failOnErrors, PASSWORD, signIn } from './page';

/** The day of the last session of an answer of the stand-in, as the page writes it: the image test
 * dates the last sessions of EXMPL.SW from today (`docker/test-image.sh`). */
function lastSession(answer: string): string {
	const bars = JSON.parse(readFileSync(`${process.env.EODHD_ANSWERS}/${answer}`, 'utf8'));
	const [year, month, day] = (bars.at(-1).date as string).split('-');
	return `${day}.${month}.${year}`;
}
const fetched = () => lastSession('eod/EXMPL.SW');
const refreshed = () => lastSession('refresh/eod/EXMPL.SW');

const ticker = 'Symbole avec le suffixe de sa bourse';
const emptyTicker = "Symbole de l'étude vide, avec le suffixe de sa bourse";

async function openStudies(page: Page) {
	await page.getByRole('navigation').getByRole('link', { name: 'Études' }).click();
	await expect(page.getByRole('heading', { level: 1 })).toHaveText('Études');
}

test('a member creates a study from a fetch and reads it as the form', async ({ page }) => {
	failOnErrors(page);
	await page.goto('/');
	await signIn(page, 'Anna', PASSWORD);

	await openStudies(page);
	await expect(page.getByText("Aucune étude pour l'instant.")).toBeVisible();
	await page.getByRole('link', { name: 'Nouvelle étude' }).click();
	const fromFetch = page.getByRole('region', {
		name: "À partir des données d'EODHD"
	});
	await fromFetch.getByLabel(ticker).fill('EXMPL.SW');
	await fromFetch.getByRole('button', { name: 'Chercher la société' }).click();
	await expect(fromFetch.getByRole('heading', { name: 'Example Foods SA' })).toBeVisible();
	await expectSoundPage(page);
	await fromFetch.getByRole('button', { name: "Créer l'étude" }).click();

	// The header and the five sections, for reading.
	await expect(page.getByRole('heading', { level: 1 })).toHaveText('Example Foods SA');
	await expect(page.getByText('Brouillon')).toBeVisible();
	await expect(page.getByText(`119.40 CHF du ${fetched()}`, { exact: true })).toBeVisible();
	for (const title of [
		'1. Analyse visuelle des ventes, bénéfices et cours',
		'2. Évaluation de la gestion',
		'3. Historique cours / bénéfice',
		'4. Risque et rendement sur 5 ans',
		'5. Potentiel à 5 ans'
	]) {
		await expect(page.getByRole('button', { name: title })).toHaveAttribute(
			'aria-expanded',
			'true'
		);
	}
	await expect(page.getByRole('columnheader', { name: 'D · A÷C' })).toBeVisible();
	await expect(
		page.getByRole('columnheader', { name: 'B · % rendement des c. propres' })
	).toBeVisible();

	// A cell names its source, and its details give date, author and earlier values.
	const sales = page.getByRole('button', {
		name: /^10'400(\.\d+)? \(Ventes 2024, d'EODHD\)( pas encore vérifié)?$/
	});
	await sales.click();
	const details = page.getByRole('region', { name: 'Ventes 2024' });
	await expect(details.getByText('Anna')).toBeVisible();
	await expect(details.getByText('Aucune')).toBeVisible();
	await expectSoundPage(page);

	// The fold state is kept for this member, after signing out.
	await page.getByRole('button', { name: '3. Historique cours / bénéfice' }).click();
	// Story 3.12: the first C/B of the section is followed by its full form for screen readers.
	await expect(
		page.getByText(/^C\/B \(cours ÷ bénéfice par action\) moyen .* · C\/B actuel/)
	).toBeVisible();
	await page.getByRole('button', { name: 'Se déconnecter' }).click();
	await page.getByLabel('Nom').fill('Anna');
	await page.getByLabel('Mot de passe').fill(PASSWORD);
	await page.getByRole('button', { name: 'Se connecter' }).click();
	await openStudies(page);
	await expect(page.getByRole('cell', { name: 'Brouillon' })).toBeVisible();
	await page.getByRole('link', { name: 'Example Foods SA' }).click();
	await expect(
		page.getByRole('button', { name: '3. Historique cours / bénéfice' })
	).toHaveAttribute('aria-expanded', 'false');

	// The price, refreshed by a run of one security: its split feed, the pause of a run, its prices.
	await page.getByRole('button', { name: 'Actualiser le cours' }).click();
	await expect(page.getByText('Le cours est actualisé.')).toBeVisible({ timeout: 30_000 });
	await expect(page.getByText(`121.80 CHF du ${refreshed()}`, { exact: true })).toBeVisible();

	// Another number format.
	await page.getByRole('link', { name: 'Mon compte' }).click();
	await page.getByLabel('Format des nombres').selectOption({ label: '1\u00a0234,56' });
	await page.getByRole('button', { name: 'Enregistrer le format des nombres' }).click();
	await expect(page.getByText('Les nombres suivent désormais ce format.')).toBeVisible();
	await openStudies(page);
	await page.getByRole('link', { name: 'Example Foods SA' }).click();
	await expect(page.getByText(`121,80 CHF du ${refreshed()}`, { exact: true })).toBeVisible();
	await expect(
		page.getByRole('button', {
			name: /^10\s400(,\d+)? \(Ventes 2024, d'EODHD\)( pas encore vérifié)?$/
		})
	).toBeVisible();

	// A second creation opens the study that exists.
	await openStudies(page);
	await page.getByRole('link', { name: 'Nouvelle étude' }).click();
	await fromFetch.getByLabel(ticker).fill('EXMPL.SW');
	await fromFetch.getByRole('button', { name: 'Chercher la société' }).click();
	await expect(page.getByRole('heading', { level: 1 })).toHaveText('Example Foods SA');
});

test('a member creates an empty study for figures typed by hand', async ({ page }) => {
	failOnErrors(page);
	await page.goto('/');
	await signIn(page, 'Anna', PASSWORD);
	await openStudies(page);
	await page.getByRole('link', { name: 'Nouvelle étude' }).click();
	const empty = page.getByRole('region', { name: 'Étude vide' });
	await empty.getByLabel(emptyTicker).fill('HAND.SW');
	await empty.getByLabel('Monnaie de cotation').fill('CHFX');
	await empty.getByRole('button', { name: 'Créer une étude vide' }).click();
	await expect(
		empty.getByText('Tapez la monnaie de cotation en trois lettres, comme CHF.')
	).toBeVisible();
	await expect(empty.getByLabel(emptyTicker)).toHaveValue('HAND.SW');
	await empty.getByLabel('Monnaie de cotation').fill('chf');
	await empty.getByLabel('Nom de la société (facultatif)').fill('Example Hand AG');
	await empty.getByRole('button', { name: 'Créer une étude vide' }).click();
	await expect(page.getByRole('heading', { level: 1 })).toHaveText('Example Hand AG');
	await expect(page.getByText('Cette étude ne contient encore aucun fait.')).toBeVisible();
	await expectSoundPage(page);
	await openStudies(page);
	await expect(page.getByRole('row')).toHaveCount(3);

	// On a phone, each study is a card, nothing scrolls sideways, and no study is created there
	// (UX review 2026-12-18, items 3 and 4).
	await page.setViewportSize({ width: 390, height: 844 });
	await expect(page.getByRole('row')).toHaveCount(0);
	const cards = page.getByRole('list', { name: 'Études' }).getByRole('listitem');
	await expect(cards).toHaveCount(2);
	const hand = cards.filter({ hasText: 'Example Hand AG' });
	await expect(hand.getByRole('term')).toHaveText([
		'Zone',
		'Position dans la fourchette',
		'Hausse/baisse',
		'Rendement total, % par an',
		'Croissance du BPA, % par an',
		'Date du cours',
		'État',
		'Dernière validation',
		'Notes'
	]);
	await expect(hand.getByRole('definition').nth(6)).toHaveText('Brouillon');
	await expect(page.getByRole('link', { name: 'Nouvelle étude' })).toHaveCount(0);
	expect(await page.evaluate(() => document.documentElement.scrollWidth)).toBeLessThanOrEqual(390);
	await expectSoundPage(page);
	await hand.getByRole('link', { name: 'Example Hand AG' }).click();
	await expect(page.getByRole('heading', { level: 1 })).toHaveText('Example Hand AG');
});
