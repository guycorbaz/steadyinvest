// Story 3.13 (E03-REQ-180) — a validated study whose latest price became stale. `list.test.ts`
// validated JMP.SW; `docker/test-image.sh` then dates its price 29.11.2026, as time alone would,
// always more than 7 days ago.
import { expect, test } from '@playwright/test';
import { expectSoundPage, failOnErrors, PASSWORD, signIn } from './page';

test('the zone of a validated study with a stale price is provisional, in words', async ({
	page
}) => {
	failOnErrors(page);
	await page.setViewportSize({ width: 1280, height: 900 });
	await page.goto('/');
	await signIn(page, 'Anna', PASSWORD);
	await page.getByRole('navigation').getByRole('link', { name: 'Études' }).click();
	const row = page.getByRole('row').filter({ hasText: 'Example Jump SA' });
	await expect(row.getByRole('cell').first()).toHaveText("Zone d'achat, provisoire");
	await expect(row.getByRole('cell').nth(1).getByRole('img')).toHaveAccessibleName(
		"5,3 % de la fourchette · Zone d'achat, provisoire"
	);
	await expect(row.getByRole('cell').nth(5)).toHaveText('29.11.2026 (périmé)');
	const clock = row.locator('[data-stale-clock]');
	await expect(clock).toHaveAccessibleName('Cours du 29.11.2026, périmé : zone provisoire');
	await clock.focus();
	await expect(row.locator('[data-stale-tip]')).toHaveText(
		'Cours du 29.11.2026, périmé : zone provisoire'
	);
	await expect(row.locator('[data-stale-tip]')).toBeVisible();
	// Nothing of the next rows covers it, and their company cells are sticky too.
	const covered = await row.locator('[data-stale-tip]').evaluate((tip) => {
		const box = tip.getBoundingClientRect();
		return [0.1, 0.5, 0.9].some((x) =>
			[0.1, 0.5, 0.9].some(
				(y) => document.elementFromPoint(box.left + box.width * x, box.top + box.height * y) !== tip
			)
		);
	});
	expect(covered).toBe(false);
	await expectSoundPage(page);
	// The study page says it too.
	await row.getByRole('link', { name: 'Example Jump SA' }).click();
	const verdict = page.getByRole('region', { name: "Verdict de l'étude" });
	await expect(verdict).toContainText('périmé');
	await expect(verdict.locator('[data-at-price]').getByRole('img')).toHaveAccessibleName(
		"5,3 % de la fourchette · Zone d'achat, provisoire"
	);
});
