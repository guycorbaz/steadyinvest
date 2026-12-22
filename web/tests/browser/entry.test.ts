// Anna takes the lock of the study that `studies.test.ts` created, checks figures with Space,
// types a figure with Enter and gives one back with Escape, types each judgment and opens the
// details of one. A ✓ cell is not typed; a change without the lock, or on an earlier version, is
// refused, and a lost lock ends editing. Her number format is `1 234,56` since that test.
import { expect, test, type Page } from '@playwright/test';
import { expectSoundPage, failOnErrors, PASSWORD, signIn } from './page';

async function openStudy(page: Page) {
	await page.getByRole('navigation').getByRole('link', { name: 'Études' }).click();
	await page.getByRole('link', { name: 'Example Foods SA' }).click();
	await expect(page.getByRole('heading', { level: 1 })).toHaveText('Example Foods SA');
}

/** Do something that sends one change, and wait until the server answered and the page says so. */
async function saving(page: Page, action: () => Promise<void>) {
	const answered = page.waitForResponse((r) => /\/(entries|undo)$/.test(r.url()));
	await action();
	expect((await answered).status()).toBe(200);
	await expect(page.getByText(/^Enregistré à \d\d:\d\d$/)).toBeVisible();
}

test('a member checks and types figures and types every judgment', async ({ page }) => {
	failOnErrors(page);
	await page.goto('/');
	await signIn(page, 'Anna', PASSWORD);
	await openStudy(page);

	// Reading: no field to type in.
	await expect(page.getByLabel('C/B moyen haut', { exact: true })).toHaveCount(0);
	await page.getByRole('button', { name: 'Modifier' }).click();
	await expect(page.getByRole('button', { name: 'Terminer la modification' })).toBeVisible();
	await expectSoundPage(page);

	// E03-REQ-128 — the figures of EODHD are trusted: none of this study is suspicious, so N
	// finds nothing to check and says so, and no figure carries a mark.
	await expect(page.getByRole('button', { name: /, validé\)$/ })).toHaveCount(0);
	await expect(page.locator('[data-suspicious-mark], [data-typed-mark]')).toHaveCount(0);
	await expect(page.getByText(/^Chiffres suspects/)).toHaveCount(0);
	const first = page.locator('#cell-2019-sales');
	await first.focus();
	await page.keyboard.press('n');
	await expect(page.getByText('Il ne reste aucun chiffre à vérifier.')).toBeVisible();
	await expect(first).toBeFocused();
	// E03-REQ-142 — a member still checks any figure on purpose: Space sets ✓.
	await expect(first).toHaveAccessibleName(/^[\d\s]+(,\d+)? \(Ventes 2019, d'EODHD\)$/);
	await saving(page, () => page.keyboard.press(' '));
	await expect(first).toHaveAccessibleName(/\(Ventes 2019, d'EODHD, validé\)$/);
	await page.locator('#cell-2019-eps').focus();
	await expect(page.locator(':focus')).toHaveAccessibleName(/\(Bénéfice par action 2019, d'EODHD\)$/);
	await saving(page, () => page.keyboard.press(' '));
	await expect(page.locator(':focus')).toHaveAccessibleName(/, validé\)$/);
	// Space on a ✓ cell: to review, never untagged again.
	await saving(page, () => page.keyboard.press(' '));
	await expect(page.locator(':focus')).toHaveAccessibleName(
		/\(Bénéfice par action 2019, d'EODHD, à revoir\)$/
	);
	// N goes to a figure to review, from anywhere.
	await first.focus();
	await page.keyboard.press('n');
	await expect(page.locator('#cell-2019-eps')).toBeFocused();
	await page.locator('#cell-2019-high_price').focus();
	await expect(page.locator(':focus')).toHaveAccessibleName(/\(Cours haut 2019, d'EODHD\)$/);
	// A ✓ cell is protected: it is not typed until its ✓ is cleared, and the page says why.
	const checked = page.getByRole('button', { name: /\(Ventes 2019, d'EODHD, validé\)$/ });
	await checked.focus();
	await page.keyboard.press('Enter');
	await expect(page.getByText(/Ce chiffre est vérifié \(✓\)\. Retirez d'abord le ✓/)).toBeVisible();
	await expect(page.getByRole('textbox', { name: 'Ventes 2019', exact: true })).toHaveCount(0);
	await expect(checked).toBeFocused();
	// E03-REQ-42 — no action checks more than one cell.
	await expect(page.getByRole('button', { name: /tout|toutes|all/i })).toHaveCount(0);

	// E03-REQ-35, 36, 38 — Enter saves a typed figure with a comma; Escape gives the value back.
	const sales = page.getByRole('button', { name: /\(Ventes 2024, d'EODHD\)$/ });
	await sales.focus();
	await page.keyboard.press('Enter');
	const field = page.getByRole('textbox', { name: 'Ventes 2024', exact: true });
	await expect(field).toBeFocused();
	await field.fill('10500,5');
	await saving(page, () => page.keyboard.press('Enter'));
	const typed = page.getByRole('button', { name: /^10\s501 \(Ventes 2024, saisi par un membre\)$/ });
	await expect(typed).toBeFocused();
	// E03-REQ-138, 141 — a typed figure carries ✎ and says, as its description, who typed it and
	// the value of EODHD it replaces; the line at the top names it. 10 500,5 from 10 400 is not
	// suspicious.
	await expect(typed.locator('[data-typed-mark]')).toHaveText('✎');
	await expect(typed.locator('[data-suspicious-mark]')).toHaveCount(0);
	await expect(typed).toHaveAccessibleDescription(
		/^saisi à la main\. Saisi par Anna le \d\d\.\d\d\.\d{4} \d\d:\d\d\. Il remplace 10\s400 d'EODHD\.$/
	);
	// Its tooltip, shown on focus, outside the scrolling table; Escape closes it (WCAG 1.4.13).
	await expect(page.locator('[data-typed-tip]')).toBeVisible();
	await page.keyboard.press('Escape');
	await expect(page.locator('[data-typed-tip]')).toHaveCount(0);
	await expect(typed).toBeFocused();
	await expect(page.locator('[data-typed-summary]')).toHaveText(
		/^✎\s*1 chiffre saisi à la main :\s*Ventes 2024 \(Anna\)$/
	);
	await page.keyboard.press('Enter');
	await field.fill('1');
	await page.keyboard.press('Escape');
	await expect(typed).toBeFocused();
	await expect(field).toHaveCount(0);
	// The details of the typed figure name Anna and keep the fetched value.
	await expect(
		page.getByRole('region', { name: 'Ventes 2024' }).getByText('Anna', { exact: true })
	).toBeVisible();

	// E03-REQ-45 — each judgment, a point or a comma; Tab saves; Escape gives the value back.
	const judgments: [string, string][] = [
		['C/B moyen haut', '18,5'],
		['C/B moyen bas', '11'],
		['Bénéfice par action estimé haut', '14.2'],
		['Bénéfice par action estimé bas', '9,1'],
		['Croissance estimée des ventes, % par an', '5'],
		['Croissance estimée du bénéfice par action, % par an', '6,5'],
		["Plus bas sévère récent, pour l'option (c)", '80'],
		["Dividende actuel sur l'année, pour l'option (d)", '3,2']
	];
	for (const [label, value] of judgments) {
		await page.getByLabel(label, { exact: true }).fill(value);
		await saving(page, () => page.keyboard.press('Tab'));
	}
	// Leaving the field by a click elsewhere saves too.
	const growth = page.getByLabel('Croissance estimée des ventes, % par an', { exact: true });
	await growth.fill('5,5');
	await saving(page, () => page.getByRole('heading', { level: 1 }).click());
	await expect(growth).toHaveValue('5,5');
	const highPe = page.getByLabel('C/B moyen haut', { exact: true });
	await expect(highPe).toHaveValue('18,5');
	await highPe.fill('99');
	await page.keyboard.press('Escape');
	await expect(highPe).toHaveValue('18,5');
	// E03-REQ-49 — the server calculated section 4 again.
	// Story 3.12: each abbreviation is followed by its full form for screen readers.
	await expect(
		page.getByText(
			/^C\/B \(cours ÷ bénéfice par action\) haut 18,5 × BPA \(bénéfice par action\) estimé haut 14,20 = /
		)
	).toBeVisible();

	// E03-REQ-46 to 48 — the option, an excluded year, the rationale.
	await saving(page, () => page.getByRole('radio', { name: '(c) plus bas sévère récent' }).check());
	await expect(page.getByText(/^\(c\) plus bas sévère récent = 80,00 · retenu$/)).toBeVisible();
	await saving(page, () => page.getByRole('checkbox', { name: 'Laisser 2019 de côté' }).check());
	// N in a field is a letter: it does not move to the next figure to check.
	const rationale = page.getByLabel('Justification', { exact: true });
	await rationale.fill('Marques solides.\nMarges stables. Croissa');
	await page.keyboard.type('nce.');
	await expect(rationale).toBeFocused();
	await expect(rationale).toHaveValue('Marques solides.\nMarges stables. Croissance.');
	await saving(page, () => page.keyboard.press('Tab'));

	// E03-REQ-44 — a typed price.
	await page.getByLabel('Saisir le cours').fill('123,4');
	await saving(page, () => page.keyboard.press('Enter'));
	await expect(page.getByText(/^123,40 CHF du \d\d\.\d\d\.\d{4}$/)).toBeVisible();

	// E03-REQ-50, 51 — the details of a judgment.
	await page.getByRole('button', { name: 'Détails de C/B moyen haut' }).click();
	const details = page.getByRole('region', { name: 'Détails de C/B moyen haut' });
	await expect(details.getByText('Anna', { exact: true })).toBeVisible();
	await expect(details.getByText(/^ssg-\d+\.\d+\.\d+$/)).toBeVisible();
	await expect(details.getByText(/^Ventes 2024 : 10\s500,5 CHF \(révision 2\)$/)).toBeVisible();
	await expectSoundPage(page);

	// E03-REQ-37 — a save that does not reach the server keeps its value and offers Retry.
	await page.route('**/app/studies/*/entries', (route) => route.abort());
	const lowPe = page.getByLabel('C/B moyen bas', { exact: true });
	await lowPe.fill('12');
	await page.keyboard.press('Enter');
	await expect(page.getByText(/^Non enregistré — Le serveur ne répond pas/)).toBeVisible();
	await expect(lowPe).toHaveValue('12');
	await page.unroute('**/app/studies/*/entries');
	await saving(page, () => page.getByRole('button', { name: 'Réessayer' }).click());

	// E03-REQ-67 — undo gives back the low P/E before.
	await saving(page, () => page.getByRole('button', { name: 'Annuler la saisie' }).click());
	await expect(lowPe).toHaveValue('11');

	// E03-REQ-32, 33 — without the token, or on an earlier version, nothing changes.
	const id = page.url().split('/').pop()!;
	const answers = await page.evaluate(async (id) => {
		const token = JSON.parse(sessionStorage.getItem(`steadyinvest-lock-${id}`)!).token;
		const study = await (await fetch(`/app/studies/${id}`)).json();
		const send = async (token: string | null, version: number) => {
			const response = await fetch(`/app/studies/${id}/entries`, {
				method: 'POST',
				headers: { 'content-type': 'application/json' },
				body: JSON.stringify({
					token,
					version,
					entry: { kind: 'judgment', field: 'judged_avg_high_pe', value: '1' }
				})
			});
			return [response.status, (await response.json()).code];
		};
		return [
			await send(crypto.randomUUID(), study.version),
			await send(token, study.version - 1),
			study.version
		];
	}, id);
	expect(answers.slice(0, 2)).toEqual([
		[409, 'no_lock'],
		[409, 'stale_version']
	]);

	// A lock that ended elsewhere: the next save is refused, and the page leaves editing.
	await page.evaluate(async (id) => {
		const token = JSON.parse(sessionStorage.getItem(`steadyinvest-lock-${id}`)!).token;
		await fetch(`/app/studies/${id}/lock/end`, {
			method: 'POST',
			headers: { 'content-type': 'application/json' },
			body: JSON.stringify({ token })
		});
	}, id);
	await lowPe.fill('13');
	await page.keyboard.press('Enter');
	await expect(page.getByText(/Vous ne tenez plus la main de modification de cette étude/)).toBeVisible();
	// E03-REQ-58 — when and why, and the value not saved stays in its field, read-only.
	await expect(
		page.getByText(/^Votre modification a été terminée ailleurs à \d\d:\d\d\. Les saisies/)
	).toBeVisible();
	await expect(lowPe).toHaveValue('13');
	await expect(lowPe).toHaveAttribute('readonly');
	await expect(page.getByRole('button', { name: 'Terminer la modification' })).toHaveCount(0);
	await page.getByRole('button', { name: 'Modifier à nouveau' }).click();
	await expect(lowPe).not.toHaveAttribute('readonly');
	await lowPe.press('Escape');

	// The lock ends; every entry is there after reading the study again.
	await page.getByRole('button', { name: 'Terminer la modification' }).click();
	await expect(page.getByRole('button', { name: 'Modifier' })).toBeVisible();
	await page.reload();
	const kept = page.getByRole('region', { name: 'Jugements' });
	await expect(kept.getByText('18,5', { exact: true })).toBeVisible();
	await expect(kept.getByText('Marques solides.')).toBeVisible();
	await expect(page.getByRole('button', { name: /^10\s501 \(Ventes 2024, saisi par un membre\)( pas encore vérifié)?$/ })).toBeVisible();
});
