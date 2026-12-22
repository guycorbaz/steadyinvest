// Story 3.12 — every term of the study is explained in plain words. Anna (studies level, French)
// reads the study of CNSTR.SW, created by `readable.test.ts`: an abbreviation of section 3 carries
// its full form, the help of the average high P/E spells out C/B and leads with Tab to its term in
// the glossary, which a keyboard alone goes through and which reads at 390 px; a click on the link
// of a bubble opened by the pointer leads there too. Gina (English, from `shared.test.ts`) reads
// the glossary in English. Nothing is saved.
import { expect, test } from '@playwright/test';
import { expectSoundPage, failOnErrors, PASSWORD, signIn } from './page';

const NAME = 'Constructed Large Figures SA';

test('a member goes from a help bubble to its term in the glossary', async ({ page }) => {
	failOnErrors(page);
	await page.setViewportSize({ width: 1280, height: 900 });
	await page.goto('/');
	await signIn(page, 'Anna', PASSWORD);
	await page.getByRole('navigation').getByRole('link', { name: 'Études' }).click();

	// E03-REQ-165 — the list of studies and the study link to the glossary.
	await expect(page.locator('[data-glossary]')).toHaveAttribute('href', '/glossary');
	await page.getByRole('link', { name: NAME }).click();
	await expect(page.getByRole('heading', { level: 1 })).toHaveText(NAME);
	await expect(page.locator('[data-glossary]')).toHaveText('Glossaire');

	// E03-REQ-163 — the abbreviations of section 3, folded or not, show their full form under the
	// pointer (their title); a screen reader hears it once, after the first C/B of the section.
	const abbreviations = page.locator('#s3-body abbr[data-abbr]', { hasText: 'C/B' });
	expect(await abbreviations.count()).toBeGreaterThan(1);
	for (const one of await abbreviations.all())
		await expect(one).toHaveAttribute('title', 'cours ÷ bénéfice par action');
	await abbreviations.first().hover();
	await expect(abbreviations.first()).toHaveCSS('text-decoration-line', 'underline');
	const spoken = page.locator('#s3-body abbr[data-abbr] + span.sr-only');
	await expect(spoken.filter({ hasText: 'cours ÷ bénéfice par action' })).toHaveCount(1);
	await expect(spoken.first()).toHaveText(/^\s*\(cours ÷ bénéfice par action\)$/);

	// E03-REQ-159 — the help of the average high P/E says first what a C/B is, spelled out.
	const help = page.getByRole('button', { name: 'Aide : C/B moyen haut' });
	await help.focus();
	const bubble = page.locator(`#${await help.getAttribute('aria-controls')}`);
	await expect(bubble).toBeVisible();
	await expect(help).toHaveAccessibleDescription(
		/^Le C\/B \(cours ÷ bénéfice par action\) indique combien d'années de bénéfice coûte une action/
	);

	// E03-REQ-162 — Tab from the "?" reaches "Glossaire" and the bubble stays; Escape there closes
	// it and gives the focus back to the "?".
	const link = bubble.getByRole('link', { name: 'Glossaire' });
	await page.keyboard.press('Tab');
	await expect(link).toBeFocused();
	await expect(bubble).toBeVisible();
	await expectSoundPage(page);
	// Tab out of the link: the bubble closes.
	await page.keyboard.press('Tab');
	await expect(bubble).toBeHidden();
	expect(await page.evaluate(() => document.activeElement?.closest('[data-help-bubble]') ?? null)).toBeNull();
	await help.focus();
	await page.keyboard.press('Tab');
	await expect(link).toBeFocused();
	await page.keyboard.press('Escape');
	await expect(bubble).toBeHidden();
	await expect(help).toBeFocused();
	// Again, and Enter: the glossary opens at the term of the bubble, its heading focused.
	await help.blur();
	await help.focus();
	await page.keyboard.press('Tab');
	await expect(link).toBeFocused();
	await page.keyboard.press('Enter');
	await expect(page).toHaveURL(/\/glossary#high-low-pe$/);
	await expect(page.getByRole('heading', { level: 1 })).toHaveText('Glossaire');
	const term = page.locator('#high-low-pe-term');
	await expect(term).toHaveText('C/B haut et C/B bas');
	await expect(term).toBeFocused();
	await expect(term).toBeInViewport();

	// E03-REQ-164, 166, 167 — every term has its own anchor, in the member's language; the P/E
	// says « aussi appelé PER ».
	await expect(page.locator('[data-term]')).toHaveCount(53);
	await expect(page.locator('#pe')).toContainText('C/B (cours ÷ bénéfice par action), aussi appelé PER');
	// From the list of terms, with the keyboard alone.
	const terms = page.getByRole('navigation', { name: 'Termes' });
	await terms.getByRole('link', { name: "Division d'actions (split)", exact: true }).focus();
	await page.keyboard.press('Enter');
	await expect(page).toHaveURL(/\/glossary#split$/);
	await expect(page.locator('#split-term')).toBeFocused();
	await expectSoundPage(page);

	// At 390 px, the glossary reads without scrolling sideways.
	await page.setViewportSize({ width: 390, height: 844 });
	await expect(page.locator('#split')).toBeVisible();
	expect(await page.evaluate(() => document.documentElement.scrollWidth)).toBeLessThanOrEqual(390);
	await expectSoundPage(page);
});

test('a click on the link of a bubble opened by the pointer opens the glossary at its term', async ({
	page
}) => {
	failOnErrors(page);
	await page.setViewportSize({ width: 1280, height: 900 });
	await page.goto('/');
	await signIn(page, 'Anna', PASSWORD);
	await page.getByRole('navigation').getByRole('link', { name: 'Études' }).click();
	await page.getByRole('link', { name: NAME }).click();
	// The "?" of the sales column, under the pointer: the column keeps its own name, without the
	// bubble's words or its link (E03-REQ-157, 162).
	const column = page.getByRole('button', { name: 'Aide : Ventes' });
	await column.hover();
	const bubble = page.locator(`#${await column.getAttribute('aria-controls')}`);
	await expect(bubble).toBeVisible();
	await expect(bubble).toHaveAccessibleName('Aide : Ventes');
	await expect(page.getByRole('columnheader', { name: 'Ventes', exact: true })).toHaveCount(1);
	await bubble.getByRole('link', { name: 'Glossaire' }).click();
	await expect(page).toHaveURL(/\/glossary#sales$/);
	await expect(page.locator('#sales-term')).toBeFocused();
	await expect(page.locator('#sales-term')).toHaveText('Ventes');
});

test('the glossary in English', async ({ page }) => {
	failOnErrors(page);
	await page.goto('/');
	await signIn(page, 'Gina', PASSWORD);
	await page.getByRole('navigation').getByRole('link', { name: 'Studies' }).click();
	await page.locator('[data-glossary]').click();
	await expect(page.getByRole('heading', { level: 1 })).toHaveText('Glossary');
	await expect(page.locator('[data-term]')).toHaveCount(53);
	await expect(page.locator('#pe-term')).toHaveText('P/E ratio (price ÷ earnings per share)');
	await expect(page.locator('#eps-term')).toHaveText('Earnings per share (EPS)');
	await expect(page.locator('#split-term')).toHaveText('Split');
	await expectSoundPage(page);
});
