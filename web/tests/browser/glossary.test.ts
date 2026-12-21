// Story 3.12 — every term of the study is explained in plain words. Anna (studies level, French)
// reads the study of CNSTR.SW, created by `readable.test.ts`: an abbreviation of section 3 carries
// its full form, the help of the average high P/E spells out C/B and leads with Tab to its term in
// the glossary, which a keyboard alone goes through and which reads at 390 px. Nothing is saved.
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

	// E03-REQ-163 — an abbreviation of section 3, folded or not, shows its full form under the
	// pointer (its title) and gives it to a screen reader (the hidden words after it).
	const abbreviation = page.locator('#s3-body abbr[data-abbr]', { hasText: 'C/B' }).first();
	await expect(abbreviation).toHaveAttribute('title', 'cours ÷ bénéfice par action');
	await abbreviation.hover();
	await expect(abbreviation).toHaveCSS('text-decoration-line', 'underline');
	await expect(abbreviation.locator('xpath=following-sibling::span[1]')).toHaveText(
		/^\s*\(cours ÷ bénéfice par action\)$/
	);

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
	await expect(page.locator('[data-term]')).toHaveCount(32);
	await expect(page.locator('#pe')).toContainText('C/B (cours ÷ bénéfice par action), aussi appelé PER');
	// From the list of terms, with the keyboard alone.
	const terms = page.getByRole('navigation', { name: 'Termes' });
	await terms.getByRole('link', { name: 'Split', exact: true }).focus();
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
