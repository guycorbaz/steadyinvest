// Notes, concerns and the history of Example Hand AG, after `validation.test.ts` (E03-REQ-106 to
// 116). While Anna (administrator, French) edits, Gina (studies, English) adds a concern; Anna
// sees it beside the verdict and validates all the same. Anna reads the history, opens an earlier
// revision and copies a value from it into its field. Gina withdraws her concern and corrects her
// note; Iris (read-only) reads the notes, cannot add one and downloads the PDF; on a phone, Gina sees only the
// verdict bar, the judgments and the notes, with "Add a note".
//
// With SCREENS set to a folder, the test also leaves screenshots there.
import { readFile } from 'node:fs/promises';
import { expect, test, type Page } from '@playwright/test';
import { expectSoundPage, failOnErrors, PASSWORD, signIn } from './page';

const screens = process.env.SCREENS;
async function shoot(page: Page, name: string) {
	if (screens) await page.screenshot({ path: `${screens}/${name}.png`, fullPage: true });
}

const today = () => {
	const d = new Date();
	const two = (n: number) => String(n).padStart(2, '0');
	return `${two(d.getDate())}.${two(d.getMonth() + 1)}.${d.getFullYear()}`;
};
const moment = /\d\d\.\d\d\.\d{4} \d\d:\d\d/.source;

async function member(page: Page, name: string, studies: string) {
	failOnErrors(page);
	await page.goto('/');
	await signIn(page, name, PASSWORD);
	await page.getByRole('navigation').getByRole('link', { name: studies }).click();
	await page.getByRole('link', { name: 'Example Hand AG' }).click();
	await expect(page.getByRole('heading', { level: 1 })).toHaveText('Example Hand AG');
}

/** Do something that sends one change, and wait until the server answered and the page says so. */
async function saving(page: Page, action: () => Promise<void>, path = /\/entries$/) {
	const answered = page.waitForResponse((r) => path.test(r.url()));
	await action();
	expect((await answered).status()).toBe(200);
	await expect(page.getByText(/^Enregistré à \d\d:\d\d$/)).toBeVisible();
}

test('members add notes and concerns, and read the history', async ({ page, browser }) => {
	test.setTimeout(120_000);
	await page.setViewportSize({ width: 1280, height: 900 });
	await member(page, 'Anna', 'Études');
	await page.getByRole('button', { name: 'Modifier', exact: true }).click();
	await expect(page.getByRole('button', { name: 'Terminer la modification' })).toBeVisible();

	// E03-REQ-106 — Gina adds a concern while Anna edits: no lock needed.
	const gina = await (await browser.newContext()).newPage();
	await gina.setViewportSize({ width: 1280, height: 900 });
	await member(gina, 'Gina', 'Studies');
	await expect(
		gina.getByText(/^Anna has been editing this study since \d\d:\d\d\. You can read it and add a note\.$/)
	).toBeVisible();
	await gina.getByLabel('New note').fill('Debt doubled in 2024.\n<b>Not bold</b>');
	await gina.getByRole('checkbox', { name: 'Concern', exact: true }).check();
	await gina.getByRole('button', { name: 'Add a note', exact: true }).click();
	await expect(gina.getByText('The note is added.')).toBeVisible();
	const ginaNotes = gina.getByRole('region', { name: 'Notes', exact: true });
	const first = ginaNotes.locator('[data-note]').first();
	await expect(first).toContainText(new RegExp(`Gina\\s+${moment}\\s+Concern`));
	// Plain text: the markup is shown as typed, never read.
	await expect(first.getByText('<b>Not bold</b>', { exact: false })).toBeVisible();
	await expect(first.locator('b')).toHaveCount(0);
	// E03-REQ-109 — beside the verdict.
	const ginaConcerns = gina.getByRole('region', { name: 'Open concerns', exact: true });
	await expect(ginaConcerns).toContainText(new RegExp(`Concern of Gina, ${moment}:\\s*Debt doubled`));
	await expectSoundPage(gina);

	// Anna's next entry brings the notes; she changes the high P/E and reads the history.
	const highPe = page.getByLabel('C/B moyen haut', { exact: true });
	const before = await highPe.inputValue();
	await highPe.fill(before === '31' ? '32' : '31');
	await saving(page, () => page.keyboard.press('Enter'));
	const concerns = page.getByRole('region', { name: 'Réserves ouvertes', exact: true });
	await expect(concerns).toContainText(/Réserve de Gina, /);
	await shoot(page, 'study-with-notes-and-concern');

	// E03-REQ-113 — who, when, what: the entry and the concern, newest first.
	await page.getByRole('button', { name: 'Historique', exact: true }).click();
	const history = page.getByRole('table', { name: 'Historique', exact: true });
	const rows = history.getByRole('row');
	await expect(rows.nth(1).getByRole('cell').nth(1)).toHaveText('Anna');
	await expect(rows.nth(1).getByRole('cell').nth(2)).toHaveText('Jugement : C/B moyen haut');
	await expect(rows.nth(2).getByRole('cell').nth(1)).toHaveText('Gina');
	await expect(rows.nth(2).getByRole('cell').nth(2)).toHaveText('Réserve');
	await expect(history.getByRole('cell', { name: 'Validation', exact: true }).first()).toBeVisible();
	await expect(history.getByRole('cell', { name: 'Étude créée' })).toHaveCount(1);

	// E03-REQ-114 — the revision before the entry, for reading, with its verdict.
	const latest = await rows.nth(1).getByRole('button').innerText();
	const number = Number(latest.replace(/\D/g, '')) - 1;
	await history.getByRole('button', { name: `Ouvrir la révision ${number}`, exact: true }).click();
	const old = page.getByRole('region', { name: new RegExp(`^Révision ${number}, par `) });
	await expect(old).toBeVisible();
	await expect(old.getByRole('region', { name: `Verdict de la révision ${number}` })).toBeVisible();
	// The focus goes to the revision, below the list (UX review 2026-12-18, item 10).
	await expect(page.locator('#revision-title')).toBeFocused();
	await expectSoundPage(page);

	// Checks in a row by one member are one line, opened with the keyboard (UX review, item 10).
	const group = history.locator('[data-group]').first();
	await expect(group.getByRole('cell').nth(2)).toHaveText(/^Anna a vérifié \d+ chiffres$/);
	const checks = group.getByRole('button', { name: /^Afficher les \d+ vérifications de Anna$/ });
	await expect(checks).toHaveAttribute('aria-expanded', 'false');
	const count = Number((await group.getByRole('cell').nth(2).innerText()).replace(/\D/g, ''));
	const shownChecks = history.getByRole('cell', { name: /^Vérification : / });
	const closed = await shownChecks.count();
	await checks.focus();
	await page.keyboard.press('Enter');
	await expect(checks).toHaveAttribute('aria-expanded', 'true');
	await expect(shownChecks).toHaveCount(closed + count);
	await page.keyboard.press('Enter');
	await expect(shownChecks).toHaveCount(closed);
	// One kind only: the validations, set apart.
	await page.getByRole('radio', { name: 'Validations', exact: true }).check();
	await expect(history.locator('tbody tr:not([data-validation])')).toHaveCount(0);
	await expect(history.locator('tbody tr[data-validation]').first()).toHaveText(/Validation/);
	await page.getByRole('radio', { name: 'Tout', exact: true }).check();
	await expect(rows.nth(1).getByRole('cell').nth(2)).toHaveText('Jugement : C/B moyen haut');
	await expectSoundPage(page);
	await shoot(page, 'history-panel');

	// E03-REQ-115 — "Copy this value" puts the earlier value in its field, unsaved.
	await old.getByRole('button', { name: 'Copier cette valeur : C/B moyen haut' }).click();
	await expect(highPe).toBeFocused();
	await expect(highPe).toHaveValue(before);
	await saving(page, () => page.keyboard.press('Enter'));

	// E03-REQ-112 — the concern does not block the validation.
	await page.getByRole('button', { name: 'Valider', exact: true }).click();
	const bar = page.getByRole('region', { name: "Verdict de l'étude" });
	await expect(bar.locator('[data-state]')).toHaveText(`Validée par Anna le ${today()}`);
	await expect(concerns).toBeVisible();

	// E03-REQ-110 — Gina withdraws her concern: a record, the note stays.
	await gina.reload();
	await gina.getByRole('button', { name: /^Withdraw the concern of Gina of / }).click();
	await expect(gina.getByText('The concern is withdrawn; the note stays.')).toBeVisible();
	await expect(first).toContainText(`Concern withdrawn by Gina on ${today()}`);
	await expect(ginaConcerns).toHaveCount(0);

	// E03-REQ-108 — "Correct" writes a new note that names the earlier one.
	await first.getByRole('button', { name: /^Correct your note of / }).click();
	await expect(gina.getByLabel('New note')).toHaveValue('Debt doubled in 2024.\n<b>Not bold</b>');
	await gina.getByLabel('New note').fill('Debt doubled in 2024, from 1.2 to 2.4 bn.');
	await gina.getByRole('checkbox', { name: 'Concern', exact: true }).uncheck();
	await gina.getByRole('button', { name: 'Save the correction' }).click();
	await expect(gina.getByText('The correction is added; the earlier note stays.')).toBeVisible();
	const second = ginaNotes.locator('[data-note]').nth(1);
	await expect(second).toContainText(new RegExp(`Corrects the note of Gina of ${moment}`));
	await expect(first).toContainText('Corrected by a later note');
	await expect(first.getByRole('button', { name: /^Correct / })).toHaveCount(0);

	// A read-only member reads the notes and cannot add one.
	const iris = await (await browser.newContext()).newPage();
	await member(iris, 'Iris', 'Studies');
	await expect(
		iris.getByText(/^Anna has been editing this study since \d\d:\d\d\. You can read it\.$/)
	).toBeVisible();
	await expect(iris.getByRole('region', { name: 'Notes', exact: true }).locator('[data-note]')).toHaveCount(2);
	await expect(iris.getByRole('button', { name: 'Add a note', exact: true })).toHaveCount(0);
	await expect(iris.getByRole('button', { name: /^Correct|^Withdraw/ })).toHaveCount(0);
	// E03-REQ-117 — a read-only member downloads the study as a PDF, in English.
	const coming = iris.waitForEvent('download');
	await iris.getByRole('button', { name: 'Download as PDF' }).click();
	const pdf = await coming;
	expect(pdf.suggestedFilename()).toMatch(/^[A-Z0-9.-]+-study\.pdf$/);
	expect(await pdf.failure()).toBeNull();
	const bytes = await readFile(await pdf.path());
	expect(bytes.subarray(0, 5).toString()).toBe('%PDF-');
	await iris.context().close();

	// E03-REQ-116 — a phone: the verdict bar, the judgments, the notes and "Add a note" only.
	await gina.setViewportSize({ width: 500, height: 900 });
	await expect(gina.getByRole('region', { name: 'Verdict of the study', exact: true })).toBeVisible();
	await expect(gina.getByRole('heading', { name: 'Judgments', exact: true })).toBeVisible();
	await expect(gina.getByRole('heading', { name: 'Notes', exact: true })).toBeVisible();
	await expect(gina.getByRole('button', { name: 'Add a note', exact: true })).toBeVisible();
	for (const hidden of [
		gina.getByRole('heading', { name: /^Visual analysis/ }),
		gina.getByRole('heading', { name: 'History', exact: true }),
		gina.getByRole('button', { name: 'Edit', exact: true }),
		gina.getByRole('button', { name: 'Refresh price' }),
		gina.getByRole('button', { name: 'Compare with the validation' })
	]) {
		await expect(hidden).toBeHidden();
	}
	await expectSoundPage(gina);
	await shoot(gina, 'phone');
	await gina.context().close();

	// E03-REQ-116 — on a phone the lock holder reads the judgments too: no field, each value under
	// its name.
	await page.setViewportSize({ width: 500, height: 900 });
	const judgments = page.getByRole('region', { name: 'Jugements', exact: true });
	await expect(judgments).toBeVisible();
	for (const role of ['textbox', 'radio', 'checkbox'] as const) {
		await expect(judgments.getByRole(role)).toHaveCount(0);
	}
	await expect(judgments.getByRole('button', { name: /^Accepter/ })).toHaveCount(0);
	await expect(judgments.locator('[data-judgment="judged_avg_high_pe"]')).toHaveText(/\d/);
	await expect(judgments.locator('[data-judgment="forecast_low_option"]')).toBeVisible();
	await expect(judgments.locator('[data-judgment="rationale"]')).toBeVisible();
	await expect(page.getByRole('button', { name: 'Terminer la modification' })).toBeHidden();
	await shoot(page, 'phone-lock-holder');
	await page.setViewportSize({ width: 1280, height: 900 });

	// E03-REQ-20 — the list counts the notes, the correction included.
	await page.getByRole('button', { name: 'Terminer la modification' }).click();
	await page.getByRole('navigation').getByRole('link', { name: 'Études' }).click();
	const row = page.getByRole('row', { name: /Example Hand AG/ });
	await expect(row.getByRole('cell').last()).toHaveText('2');
});
