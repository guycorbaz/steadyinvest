import AxeBuilder from '@axe-core/playwright';
import { expect, type Page } from '@playwright/test';

export const PASSWORD = 'correct horse battery';

/** Accessibility, and nothing that the content rules of the page blocked. */
export async function expectSoundPage(page: Page) {
	const { violations } = await new AxeBuilder({ page }).analyze();
	expect(violations.map((v) => `${v.id}: ${v.nodes.map((n) => n.target).join(' ')}`)).toEqual([]);
}

/** Errors in the page, and what its content rules blocked, fail the test. */
export function failOnErrors(page: Page) {
	page.on('console', (m) => {
		if (/Content Security Policy/i.test(m.text())) throw new Error(m.text());
	});
	page.on('pageerror', (e) => {
		throw e;
	});
}

export async function signIn(page: Page, name: string, password: string) {
	await page.getByLabel('Name').fill(name);
	await page.getByLabel('Password').fill(password);
	await page.getByRole('button', { name: 'Sign in' }).click();
}

/** The page that a temporary password opens. */
export async function choosePassword(page: Page, password: string) {
	await expect(page.getByRole('heading')).toHaveText('Choose your password');
	await page.getByLabel('New password').fill(password);
	await page.getByLabel('Confirm the password').fill(password);
	await page.getByRole('button', { name: 'Change the password' }).click();
}

/** An administrator's page, from the Administration menu of the top bar. */
export async function openAdministration(page: Page, name: string) {
	await page.getByRole('button', { name: 'Administration' }).click();
	await page.getByRole('navigation').getByRole('link', { name, exact: true }).click();
}

/** A day before the reference day of `docker/test-image.sh` (`STAND_IN_TODAY`, in universal time),
 * as the pages write it: the days of the answers of the stand-in. Never the clock of the test, which
 * may have passed 00:00 UTC since the answers were written. Without the variable, as in a run by
 * hand, today in universal time. */
export function standInDay(daysBefore: number): string {
	const reference = process.env.STAND_IN_TODAY ?? new Date().toISOString().slice(0, 10);
	const day = new Date(Date.parse(`${reference}T00:00:00Z`) - daysBefore * 86_400_000);
	return day.toISOString().slice(0, 10).split('-').reverse().join('.');
}

/** Choose the language of the top bar and wait until the page speaks it. The choice is saved
 * with the account before the page changes language: a page opened sooner would still read in
 * the language before. */
export async function speak(page: Page, language: 'en' | 'fr') {
	await page.locator('header select').selectOption(language);
	const signOut = language === 'en' ? 'Sign out' : 'Se déconnecter';
	await expect(page.getByRole('button', { name: signOut, exact: true })).toBeVisible();
}
