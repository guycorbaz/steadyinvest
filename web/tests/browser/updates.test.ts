// Anna chooses "Update now" in two windows: one run goes, the other is refused. The page lists both
// runs of this installation, the cause of the security that the stand-in for EODHD does not know,
// and the calls of the day (E04-REQ-01, 02, 11, 19 and 20). Then she turns scheduling on with the
// suggested 06:00 Europe/Zurich and reads the next run, and turns it off (E04-REQ-34, 37, 38).
import { expect, test } from '@playwright/test';
import { expectSoundPage, failOnErrors, openAdministration, PASSWORD, signIn } from './page';

/** The day of the next 06:00 in Zurich, as the page writes it: today before 06:00, else tomorrow. */
function nextSix(): string {
	const parts = (at: Date) =>
		Object.fromEntries(
			new Intl.DateTimeFormat('en-GB', {
				timeZone: 'Europe/Zurich',
				year: 'numeric',
				month: '2-digit',
				day: '2-digit',
				hour: '2-digit',
				hourCycle: 'h23'
			})
				.formatToParts(at)
				.map((p) => [p.type, p.value])
		);
	const now = new Date();
	const today = parts(now);
	const day = Number(today.hour) < 6 ? today : parts(new Date(now.getTime() + 86_400_000));
	return `${day.day}.${day.month}.${day.year}`;
}

test('an administrator updates by hand, one run at a time, and reads the log', async ({
	browser
}) => {
	const context = await browser.newContext();
	const first = await context.newPage();
	failOnErrors(first);
	await first.goto('/');
	await signIn(first, 'Anna', PASSWORD);
	await openAdministration(first, 'Fournisseur de données');
	const second = await context.newPage();
	failOnErrors(second);
	await second.goto('/provider');

	// EXMPL.SW takes two requests and HAND.SW one, whose split feed is unknown: with the pause of a
	// run, five seconds, it lasts longer than the two clicks.
	const windows = [first, second];
	const button = (page: (typeof windows)[0]) =>
		page.getByRole('button', { name: 'Mettre à jour maintenant' });
	for (const page of windows) await expect(button(page)).toBeEnabled();
	await Promise.all(windows.map((page) => button(page).click()));
	const refused = 'Une mise à jour est en cours.';
	const done = 'La mise à jour est terminée. Titres mis à jour : 1 ; non mis à jour : 1.';
	const seen = async (text: string) => {
		const counts = windows.map((page) => page.getByText(text, { exact: true }).count());
		return (await Promise.all(counts)).reduce((a, b) => a + b);
	};
	await expect.poll(() => seen(refused), { timeout: 30_000 }).toBe(1);
	await expect.poll(() => seen(done), { timeout: 30_000 }).toBe(1);

	// The run of `provider.test.ts`, and this one above it.
	await first.reload();
	const rows = first.getByRole('row');
	await expect(rows).toHaveCount(3);
	const moment = /^\s*\d\d\.\d\d\.\d{4} \d\d:\d\d\s*$/;
	await expect(rows.nth(1).getByRole('cell')).toHaveText([moment, moment, 'à la main', '1', /^1/, '3']);
	await expect(rows.nth(2).getByRole('cell')).toHaveText([moment, moment, 'à la main', '0', '0', '0']);
	await rows.nth(1).locator('summary').click();
	await expect(first.getByText('Liste des splits, symbole inconnu : HAND.SW')).toBeVisible();

	const used = first.getByText(/^\d+ appels utilisés aujourd'hui sur 10\D000\./);
	await expect(used).toBeVisible();
	await first.getByRole('spinbutton', { name: 'Appels par jour' }).fill('500');
	await first.getByRole('button', { name: 'Enregistrer le budget' }).click();
	await expect(first.getByText('Le budget est enregistré.')).toBeVisible();
	await expect(first.getByText(/^\d+ appels utilisés aujourd'hui sur 500\./)).toBeVisible();
	await expectSoundPage(first);

	// E04-REQ-100, 101 — the pause of a run, 5 s by default, and how long a run of the two
	// securities lasts. One second for the next tests, whose runs would else take longer.
	const length = first.locator('[data-length]');
	await expect(first.getByRole('spinbutton', { name: 'Secondes entre deux requêtes' })).toHaveValue(
		'5'
	);
	await expect(length).toHaveText('Une mise à jour des 2 titres suivis ou étudiés dure environ 20 secondes.');
	// Past 60 s the browser holds the form back; the server refuses it too (`http.rs`).
	const seconds = first.getByRole('spinbutton', { name: 'Secondes entre deux requêtes' });
	await seconds.fill('61');
	expect(await seconds.evaluate((e: HTMLInputElement) => e.checkValidity())).toBe(false);
	// Past the browser's check, the server's refusal as the page says it.
	await seconds.fill('0');
	await seconds.evaluate((e: HTMLInputElement) => (e.form!.noValidate = true));
	await first.getByRole('button', { name: 'Enregistrer la pause' }).click();
	await expect(
		first.getByRole('alert').filter({ hasText: 'Tapez un nombre entier de secondes entre 1 et 60.' })
	).toBeVisible();
	await first.getByRole('spinbutton', { name: 'Secondes entre deux requêtes' }).fill('1');
	await first.getByRole('button', { name: 'Enregistrer la pause' }).click();
	await expect(first.getByText(/^La pause est enregistrée\./)).toBeVisible();
	await expect(length).toHaveText('Une mise à jour des 2 titres suivis ou étudiés dure environ 4 secondes.');

	// Off until a time is saved; "Activer" proposes 06:00 in Europe/Zurich.
	const status = first.locator('[data-schedule]');
	await expect(status).toHaveText(/^\s*Désactivée\./);
	await expect(status).toContainText("Fuseau horaire de l'installation : Europe/Zurich.");
	await first.getByRole('button', { name: 'Activer' }).click();
	const time = first.getByLabel('Heure de mise à jour');
	const zone = first.getByLabel('Fuseau horaire');
	await expect(time).toBeFocused();
	await expect(time).toHaveValue('06:00');
	await expect(zone).toHaveValue('Europe/Zurich');
	const saveSchedule = first.getByRole('button', { name: 'Enregistrer la planification' });
	// The server's refusals as the page says them; the browser's own check is set aside.
	await time.evaluate((e: HTMLInputElement) => (e.form!.noValidate = true));
	const refusal = (text: string) => first.getByRole('alert').filter({ hasText: text });
	await zone.fill('Mars/Olympus');
	await saveSchedule.click();
	await expect(refusal('Ce fuseau horaire est inconnu. Tapez un nom comme Europe/Zurich.')).toBeVisible();
	await zone.fill('Europe/Zurich');
	await time.fill('');
	await saveSchedule.click();
	await expect(refusal('Tapez une heure du jour, par exemple 06:00.')).toBeVisible();
	await time.fill('06:00');
	// On a phone, the fields open fit the width.
	await first.setViewportSize({ width: 390, height: 844 });
	expect(await first.evaluate(() => document.documentElement.scrollWidth)).toBeLessThanOrEqual(390);
	await expectSoundPage(first);
	await first.setViewportSize({ width: 1280, height: 720 });
	// The day of the next run as the save sees it.
	const expectedDay = nextSix();
	await saveSchedule.click();
	await expect(first.getByText('La planification est enregistrée.')).toBeVisible();
	await expect(status).toContainText('Chaque jour à 06:00, fuseau horaire Europe/Zurich.');
	await expect(status).toContainText(`Prochaine mise à jour : le ${expectedDay} à 06:00.`);
	await expectSoundPage(first);
	await first.reload();
	await expect(status).toContainText('Chaque jour à 06:00');
	// Off again, so that no run starts during the next tests.
	await first.getByRole('button', { name: 'Désactiver' }).click();
	await expect(status).toHaveText(/^\s*Désactivée\./);
	await expect(status).toBeFocused();
	await expect(first.getByRole('button', { name: 'Activer' })).toBeVisible();

	// On a phone, the table scrolls in its own frame.
	await first.setViewportSize({ width: 390, height: 844 });
	expect(await first.evaluate(() => document.documentElement.scrollWidth)).toBeLessThanOrEqual(390);
	await expectSoundPage(first);
	await context.close();
});
