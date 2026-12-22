// Anna validates the study of Example Hand AG that `verdict.test.ts` and `chart.test.ts` built:
// the panel lists what blocks the validation, each item leads to its place, and "Valider" waits
// until the list is empty. Validated, the study says by whom and when; a price that moves the
// zone shows the band, a small change of a judgment marks the study changed without a band, and
// the comparison gives both figures. Gina (studies, English, from `shared.test.ts`) then edits:
// the list of studies and the watchlist show the validation, and who edits now.
import { expect, test, type Page } from '@playwright/test';
import { expectSoundPage, failOnErrors, PASSWORD, signIn } from './page';

/** Do something that sends one change, and wait until the server answered and the page says so. */
async function saving(page: Page, action: () => Promise<void>, path = /\/entries$/) {
	const answered = page.waitForResponse((r) => path.test(r.url()));
	await action();
	expect((await answered).status()).toBe(200);
	await expect(page.getByText(/^Enregistré à \d\d:\d\d$/)).toBeVisible();
}

const today = () => {
	const d = new Date();
	const two = (n: number) => String(n).padStart(2, '0');
	return `${two(d.getDate())}.${two(d.getMonth() + 1)}.${d.getFullYear()}`;
};

async function open(page: Page, name: string, studies = 'Études') {
	await page.getByRole('navigation').getByRole('link', { name: studies }).click();
	await page.getByRole('link', { name }).click();
	await expect(page.getByRole('heading', { level: 1 })).toHaveText(name);
}

const focused = (page: Page) => page.evaluate(() => document.activeElement?.id ?? '');

test('a study is validated once nothing blocks it, then compared with its validation', async ({
	page,
	browser
}) => {
	test.setTimeout(120_000);
	failOnErrors(page);
	await page.setViewportSize({ width: 1280, height: 900 });
	await page.goto('/');
	await signIn(page, 'Anna', PASSWORD);

	// A draft: the list says so, with no zone; the bar says it in text; nothing to compare.
	await page.getByRole('navigation').getByRole('link', { name: 'Études' }).click();
	const row = page.getByRole('row', { name: /Example Hand AG/ });
	await expect(row.getByRole('cell').nth(7)).toHaveText('Brouillon');
	await expect(row.getByRole('cell').nth(0)).toHaveText('—');
	await open(page, 'Example Hand AG');
	const bar = page.getByRole('region', { name: "Verdict de l'étude" });
	await expect(page.getByText('Brouillon', { exact: true })).toBeVisible();
	await expect(bar.locator('[data-state]')).toHaveCount(0);
	await expect(page.getByRole('button', { name: 'Comparer avec la validation' })).toHaveCount(0);
	await expect(page.getByRole('button', { name: 'Valider' })).toHaveCount(0);

	await page.getByRole('button', { name: 'Modifier' }).click();
	const validate = page.getByRole('button', { name: 'Valider' });
	// The panel's title counts its items (UX review 2026-12-18, item 2).
	const blockers = page.getByRole('list', { name: /^Avant de valider \(\d+\) :$/ });
	// The low P/E line was left unset by `chart.test.ts`.
	await page.getByLabel('C/B moyen bas', { exact: true }).fill('10');
	await saving(page, () => page.keyboard.press('Enter'));

	// The case of the story: three figures to review, one proposed value, an empty rationale.
	await page.getByRole('heading', { level: 1 }).click();
	// A trusted figure takes ✓ at the first Space and "to review" at the second (E03-REQ-142).
	for (const id of ['cell-2021-eps', 'cell-2023-sales', 'cell-2024-low_price']) {
		await page.locator(`#${id}`).focus();
		await saving(page, () => page.keyboard.press(' '));
		await expect(page.locator(`#${id}`)).toHaveAccessibleName(/, validé\)$/);
		await saving(page, () => page.keyboard.press(' '));
		await expect(page.locator(`#${id}`)).toHaveAccessibleName(/, à revoir\)$/);
	}
	for (const label of [
		'Bénéfice par action estimé haut',
		'Croissance estimée du bénéfice par action, % par an'
	]) {
		await page.getByLabel(label, { exact: true }).fill('');
		await saving(page, () => page.keyboard.press('Enter'));
	}

	// E03-REQ-91, 92 — the panel lists each, "Valider" is disabled.
	await expect(page.getByText('Avant de valider (3) :', { exact: true })).toBeVisible();
	// The proposed value names the judgment that it leads to, and what that judgment gives
	// (UX review, item 1).
	await expect(blockers.getByRole('listitem')).toHaveText([
		'Chiffres à revoir : 3',
		'Valeur proposée utilisée : Croissance estimée du bénéfice par action, % par an (donne Bénéfice par action estimé haut)',
		'Justification vide'
	]);
	await expect(validate).toBeDisabled();
	await expectSoundPage(page);

	// Each item leads to its place.
	await blockers.getByRole('button', { name: 'Chiffres à revoir : 3' }).click();
	await expect.poll(() => focused(page)).toBe('cell-2021-eps');
	await blockers.getByRole('button', { name: 'Justification vide' }).click();
	await expect.poll(() => focused(page)).toBe('j-rationale');
	await blockers.getByRole('button', { name: 'Valeur proposée utilisée : Croissance estimée du bénéfice par action, % par an (donne Bénéfice par action estimé haut)' }).click();
	await expect.poll(() => focused(page)).toBe('j-projected_eps_growth_pct');

	// Each one done, from the panel.
	for (let i = 3; i > 0; i -= 1) {
		await blockers.getByRole('button', { name: `Chiffres à revoir : ${i}` }).click();
		await saving(page, () => page.keyboard.press(' '));
	}
	await saving(page, () =>
		page
			.getByRole('button', {
				name: 'Accepter la valeur proposée : Croissance estimée du bénéfice par action, % par an'
			})
			.click()
	);
	await blockers.getByRole('button', { name: 'Justification vide' }).click();
	await page.keyboard.type('Croissance régulière, marges stables.');
	await saving(page, () => page.keyboard.press('Tab'));
	await expect(page.getByText("Rien n'empêche la validation.")).toBeVisible();
	await expect(validate).toBeEnabled();

	// A price inside the forecast range, 50 to about 82 (from ssg-1.7.0 the projection starts from
	// the latest fiscal year, 3, far under the line): the validation stands in a zone.
	await page.getByLabel('Saisir le cours').fill('70');
	await saving(page, () => page.keyboard.press('Enter'));
	await expect(validate).toBeEnabled();

	// E03-REQ-98, 101 — validated by Anna, today.
	await saving(page, () => validate.click(), /\/validation$/);
	const state = bar.locator('[data-state]');
	await expect(state).toHaveText(`Validée par Anna le ${today()}`);
	const zone = (await bar.locator('[data-position]').textContent())!.trim();
	// Screens §4 — validated with every input checked: the full colour of the zone.
	const box = bar.locator('[data-position]');
	await expect(box).not.toHaveClass(/hatched/);
	await expect(bar).toContainText('Toutes les données vérifiées');
	// Nothing changed since: nothing to validate again.
	await expect(blockers.getByRole('listitem')).toHaveText(["Déjà validée, rien n'a changé depuis"]);
	await expect(validate).toBeDisabled();
	const compare = page.getByRole('button', { name: 'Comparer avec la validation' });
	await expect(compare).toHaveAttribute('aria-expanded', 'false');
	await expect(page.locator('[data-band]')).toHaveCount(0);

	// E03-REQ-103 — the four criteria, as facts.
	await expect(page.getByText(/^Hausse\/baisse d'au moins 3 : /)).toBeVisible();
	await expect(page.getByText(/^Cours dans la zone d'achat : /)).toBeVisible();

	// E03-REQ-104 — a price above the range moves the zone: the band; the study stays validated.
	await page.getByLabel('Saisir le cours').fill('100');
	await saving(page, () => page.keyboard.press('Enter'));
	await expect(state).toHaveText(`Validée par Anna le ${today()}`);
	await expect(page.locator('[data-band]')).toContainText(
		`Depuis la validation du ${today()} : la zone a changé`
	);
	// E03-REQ-105 — the comparison gives both figures, the difference in text.
	await compare.click();
	await expect(compare).toHaveAttribute('aria-expanded', 'true');
	const table = page.getByRole('table', { name: /^La validation du .+ à côté des chiffres actuels$/ });
	const line = (name: string) =>
		table.getByRole('row').filter({ has: page.getByRole('rowheader', { name, exact: true }) });
	const price = line('Cours');
	await expect(price.getByRole('cell')).toHaveText(['70,00', '100,00', 'diffère']);
	await expect(line('Zone').getByRole('cell').first()).toHaveText(zone);
	await expectSoundPage(page);

	// Back to the price of the validation; then a small change of a judgment (E03-REQ-102): changed,
	// no band.
	await page.getByLabel('Saisir le cours').fill('70');
	await saving(page, () => page.keyboard.press('Enter'));
	await expect(page.locator('[data-band]')).toHaveCount(0);
	await expect(price.getByRole('cell')).toHaveText(['70,00', '70,00', 'identique']);
	const rationale = page.getByLabel('Justification', { exact: true });
	await rationale.fill('Croissance régulière, marges stables, dette faible.');
	await saving(page, () => page.keyboard.press('Tab'));
	// Changed since the validation: who validated and who changed it, said once; hatched again,
	// "Provisoire" (UX review 2026-12-18, item 6).
	await expect(state).toHaveText(
		`Validée par Anna le ${today()}, dernière révision par Anna le ${today()}`
	);
	await expect(box).toHaveClass(/hatched/);
	await expect(bar).toContainText(/Provisoire · données du \d\d\.\d\d\.\d{4}/);
	await expect(bar).not.toContainText('modifiée depuis la validation');
	// Each reading says its judgments: the draft's, and those of the validation.
	await expect(bar.locator('[data-current-judgments]')).toHaveText('Avec les jugements actuels');
	await expect(bar.locator('[data-at-price-text]')).toHaveText(
		/^Avec les jugements validés, au cours du .+ · rendement total .+ par an$/
	);
	await expect(page.locator('[data-band]')).toHaveCount(0);
	await page.getByRole('button', { name: 'Terminer la modification' }).click();

	// Gina edits the study (E03-REQ-20: the editor column).
	const gina = await (await browser.newContext()).newPage();
	failOnErrors(gina);
	await gina.goto('/');
	await signIn(gina, 'Gina', PASSWORD);
	await open(gina, 'Example Hand AG', 'Studies');
	await expect(
		gina.getByRole('region', { name: 'Verdict of the study' }).locator('[data-state]')
	).toHaveText(`Validated by Anna on ${today()}, latest revision by Anna on ${today()}`);
	await gina.getByRole('button', { name: 'Edit', exact: true }).click();
	await expect(gina.getByRole('button', { name: 'Finish editing' })).toBeVisible();

	// The list: every column filled; no note yet. The zone of the validation at the price of today,
	// which is the price of the validation (story 3.13): 70, inside the forecast range, so the place
	// in the range, the upside/downside and the return (under the forecast high) are positive — a
	// sign error would show. The EPS growth is the members' judgment (here the line's proposal,
	// accepted, about -3.8 % on this study): it may be negative.
	await page.getByRole('navigation').getByRole('link', { name: 'Études' }).click();
	await expect(row.getByRole('cell')).toHaveText([
		zone,
		/^\s*[\d\s]+,\d\s%\s*$/,
		/^(\d+,\d|—)$/,
		/^(\d+,\d %|—)$/,
		/^(-?\d+,\d %|—)$/,
		/^\d\d\.\d\d\.\d{4}$/,
		'HAND.SW',
		'Modifiée depuis la validation',
		`${today()}, Anna`,
		'Gina',
		'0'
	]);
	await expectSoundPage(page);
	// E03-REQ-13 — the watchlist: the zone of the validation.
	await page.getByRole('navigation').getByRole('link', { name: 'Liste de suivi' }).click();
	await expect(page.getByRole('heading', { level: 1 })).toHaveText('Liste de suivi');
	const watched = page.getByRole('row', { name: /HAND\.SW/ });
	await expect(watched.getByRole('cell').nth(3)).toHaveText(zone);
	// On a phone: a card with the price and the zone, nothing to fetch, nothing wider than the screen
	// (UX review 2026-12-18, items 3, 4, 14).
	await page.setViewportSize({ width: 390, height: 844 });
	const card = page
		.getByRole('list', { name: 'Liste de suivi' })
		.getByRole('listitem')
		.filter({ hasText: 'HAND.SW' });
	await expect(card.getByRole('definition')).toHaveText([/ du \d\d\.\d\d\.\d{4}$|^—$/, zone]);
	await expect(page.getByRole('button', { name: 'Chercher la société' })).toHaveCount(0);
	expect(await page.evaluate(() => document.documentElement.scrollWidth)).toBeLessThanOrEqual(390);
	await expectSoundPage(page);
	await page.setViewportSize({ width: 1280, height: 900 });

	await gina.getByRole('button', { name: 'Finish editing' }).click();
	// The lock is given back before the page closes: `notes.test.ts` edits next.
	await expect(gina.getByRole('button', { name: 'Edit', exact: true })).toBeEnabled();
	await gina.context().close();
});
