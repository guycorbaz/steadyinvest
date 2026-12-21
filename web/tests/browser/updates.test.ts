// Anna chooses "Update now" in two windows: one run goes, the other is refused or held. The page lists both
// runs of this installation, the cause of the security that the stand-in for EODHD does not know,
// and the calls of the day (E04-REQ-01, 02, 11, 19 and 20). Then she turns scheduling on with the
// suggested 06:00 Europe/Zurich and reads the next run, and turns it off (E04-REQ-34, 37, 38).
// Then Gina updates one security from its watchlist line on a phone, Iris sees no button, and
// Anna updates a selection; the log names the kind of each run (E04-REQ-102 to 108).
import { expect, test, type Page } from '@playwright/test';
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

const moment = /^\s*\d\d\.\d\d\.\d{4} \d\d:\d\d\s*$/;
/** The sessions a run brought (E04-REQ-60). The member's fetch of EXMPL.SW stored up to the day
 * before yesterday (universal time, as `docker/test-image.sh` writes the stand-in): "Refresh price"
 * brings yesterday alone, and the runs after it bring nothing new. */
const yesterday = (() => {
	const day = new Date(Date.now() - 86_400_000);
	const two = (n: number) => String(n).padStart(2, '0');
	return `${two(day.getUTCDate())}.${two(day.getUTCMonth() + 1)}.${day.getUTCFullYear()}`;
})();
const none = '—';

/** What the page says, in its status or its alert. */
const said = (page: Page, role: 'status' | 'alert', text: string) =>
	page.getByRole(role).filter({ hasText: text });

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
	const refused = 'Une mise à jour de tous les titres est en cours. Réessayez quand elle sera terminée.';
	const done = 'La mise à jour est terminée. Titres mis à jour : 1 ; non mis à jour : 1.';
	const seen = async (text: string) => {
		const counts = windows.map((page) => page.getByText(text, { exact: true }).count());
		return (await Promise.all(counts)).reduce((a, b) => a + b);
	};
	// The second click is either refused by the server, or never sent: a page that already sees
	// the run going makes its button inactive with its reason (story 4.10). Either way one run
	// starts, which the log below counts.
	const held = async () => {
		const counts = windows.map((page) =>
			page.getByText('Une mise à jour est en cours', { exact: true }).count()
		);
		return (await Promise.all(counts)).reduce((a, b) => a + b);
	};
	await expect
		.poll(async () => (await seen(refused)) + (await held()), { timeout: 30_000 })
		.toBeGreaterThanOrEqual(1);
	// The page that started the run says its end; a page following it may say it too.
	await expect.poll(() => seen(done), { timeout: 30_000 }).toBeGreaterThanOrEqual(1);

	// The run of `provider.test.ts`, the run of one security of "Refresh price" in
	// `studies.test.ts`, and this one above them.
	await first.reload();
	const rows = first.getByRole('row');
	await expect(rows).toHaveCount(4);
	await expect(rows.nth(1).getByRole('cell')).toHaveText([moment, moment, 'tous les titres', '1', /^1/, none, '3']);
	await expect(rows.nth(2).getByRole('cell')).toHaveText([moment, moment, 'un titre', '1', '0', yesterday, '2']);
	await expect(rows.nth(3).getByRole('cell')).toHaveText([moment, moment, 'tous les titres', '0', '0', none, '0']);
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
	// The statements, read once a week by default, are said apart (E04-REQ-62).
	const weekly =
		' Les comptes lus une fois par semaine ajoutent deux requêtes pour chaque titre dont les comptes sont dus.';
	await expect(first.getByRole('spinbutton', { name: 'Secondes entre deux requêtes' })).toHaveValue(
		'5'
	);
	await expect(length).toHaveText(
		'Une mise à jour des 2 titres suivis ou étudiés dure environ 20 secondes.' + weekly
	);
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
	await expect(length).toHaveText(
		'Une mise à jour des 2 titres suivis ou étudiés dure environ 4 secondes.' + weekly
	);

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

test('a member updates one security, and an administrator a selection', async ({ browser }) => {
	test.setTimeout(120_000);
	const open = async (name: string) => {
		const page = await (await browser.newContext()).newPage();
		failOnErrors(page);
		await page.goto('/');
		await signIn(page, name, PASSWORD);
		await expect(page.getByRole('heading')).toContainText(name);
		return page;
	};

	// Gina (studies, English) on a phone: one security, then one whose split feed the stand-in
	// does not know. She ticks nothing: only an administrator selects.
	const gina = await open('Gina');
	await gina.setViewportSize({ width: 390, height: 844 });
	await gina.goto('/watchlist');
	await expect(gina.getByRole('checkbox')).toHaveCount(0);
	await expect(gina.getByRole('button', { name: 'Update the selection' })).toHaveCount(0);
	// E04-REQ-118 — "Update all securities" is the administrator's.
	await expect(gina.getByRole('button', { name: 'Update all securities' })).toHaveCount(0);
	await gina.getByRole('button', { name: 'Update EXMPL.SW' }).click();
	await expect(said(gina, 'status', 'EXMPL.SW is updated.')).toBeVisible({ timeout: 30_000 });
	await gina.getByRole('button', { name: 'Update HAND.SW' }).click();
	const failed =
		'HAND.SW is not updated: its split feed could not be read (unknown ticker), so no price was asked.';
	await expect(said(gina, 'alert', failed)).toBeVisible({ timeout: 30_000 });
	expect(await gina.evaluate(() => document.documentElement.scrollWidth)).toBeLessThanOrEqual(390);
	await expectSoundPage(gina);
	await gina.context().close();

	// Iris (read-only) reads the watchlist with no button and no box.
	const iris = await open('Iris');
	await iris.goto('/watchlist');
	await expect(iris.getByRole('rowheader', { name: /EXMPL\.SW/ })).toBeVisible();
	await expect(iris.getByRole('button', { name: /^Update/ })).toHaveCount(0);
	await expect(iris.getByRole('checkbox')).toHaveCount(0);
	await iris.context().close();

	// Anna (administrator, French): a pause of five seconds, so that the selection lasts.
	const anna = await open('Anna');
	await openAdministration(anna, 'Fournisseur de données');
	const pause = anna.getByRole('spinbutton', { name: 'Secondes entre deux requêtes' });
	const savePause = async (seconds: string) => {
		await pause.fill(seconds);
		await anna.getByRole('button', { name: 'Enregistrer la pause' }).click();
		await expect(anna.getByText(/^La pause est enregistrée\./)).toBeVisible();
	};
	await savePause('5');
	// E04-REQ-112, 113 — a choice of an inactive or working button sends nothing: the requests
	// that start an update are counted, and read again at the end, once the run has ended and
	// any late request would have been sent.
	let starts = 0;
	anna.on('request', (r) => {
		const path = new URL(r.url()).pathname;
		const starting = ['/provider/runs', '/watchlist/update', '/securities/update'];
		if (r.method() === 'POST' && starting.some((s) => path.endsWith(s))) starts++;
	});
	await anna.goto('/watchlist');
	// E04-REQ-111, 112 — nothing ticked: grey, the reason beside it, and a choice does nothing.
	const updateSelection = anna.getByRole('button', { name: 'Mettre à jour la sélection' });
	await expect(updateSelection).toHaveAttribute('aria-disabled', 'true');
	await expect(updateSelection).toHaveAccessibleDescription('Cochez au moins un titre');
	await expect(anna.getByText('Cochez au moins un titre')).toBeVisible();
	const grey = await updateSelection.evaluate((e) => getComputedStyle(e).backgroundColor);
	expect(grey).toBe('rgb(203, 213, 225)');
	await expect(updateSelection).toHaveCSS('cursor', 'not-allowed');
	await updateSelection.click({ force: true });
	await expect(anna.locator('[data-outcome], [data-refusal]')).toHaveCount(0);
	await expect(anna.getByRole('button', { name: 'Mise à jour en cours…' })).toHaveCount(0);
	await expect(anna.getByRole('button', { name: 'Mettre à jour tous les titres' })).toBeVisible();
	await anna.getByRole('checkbox', { name: 'Sélectionner EXMPL.SW' }).check();
	await anna.getByRole('checkbox', { name: 'Sélectionner HAND.SW' }).check();
	await expect(updateSelection).not.toHaveAttribute('aria-disabled', 'true');
	await expect(updateSelection).toHaveCSS('cursor', 'pointer');
	await updateSelection.click();
	await expect.poll(() => starts).toBe(1);
	// E04-REQ-113 — it says that it works, a second choice does nothing, and the others wait.
	const working = anna.getByRole('button', { name: 'Mise à jour en cours…' });
	await expect(working).toHaveAttribute('aria-disabled', 'true');
	const all = anna.getByRole('button', { name: 'Mettre à jour tous les titres' });
	await working.click({ force: true });
	await all.click({ force: true });
	await expect(all).toHaveAttribute('aria-disabled', 'true');
	await expect(all).toHaveAccessibleDescription('Une mise à jour est en cours');
	await expect(anna.getByRole('checkbox', { name: 'Sélectionner EXMPL.SW' })).not.toBeChecked();
	// E04-REQ-111 — a page that did not start the run reads it from the runs: its buttons wait,
	// with the reason beside them.
	const other = await open('Anna');
	await other.goto('/watchlist');
	const otherAll = other.getByRole('button', { name: 'Mettre à jour tous les titres' });
	await expect(otherAll).toHaveAttribute('aria-disabled', 'true');
	await expect(otherAll).toHaveAccessibleDescription('Une mise à jour est en cours');
	await expect(other.getByRole('button', { name: 'Mettre à jour EXMPL.SW' })).toHaveAttribute(
		'aria-disabled',
		'true'
	);
	await expectSoundPage(other);
	// A member with the studies level does not read the runs: one security asked waits as a
	// second run, and the page says which run covers it, under its line.
	const member = await open('Gina');
	await member.goto('/watchlist');
	const one = member.getByRole('button', { name: 'Update EXMPL.SW' });
	await one.click();
	const covered =
		'An update of a selection is going, and it covers this security. Its result appears when it ends.';
	await expect(said(member, 'alert', covered)).toBeVisible();
	await expect(one).toBeFocused();
	await expectSoundPage(member);
	await member.context().close();
	// E04-REQ-117 — the page follows its run to the end and says what it did.
	const outcome = '1 titre mis à jour. 1 non mis à jour : sa ligne dit pourquoi.';
	await expect(said(anna, 'status', outcome)).toBeVisible({ timeout: 30_000 });
	// The other page saw the run end: its buttons act again.
	await expect(otherAll).not.toHaveAttribute('aria-disabled', 'true', { timeout: 10_000 });
	// Settled: the forced choices above sent nothing, only the one real choice (E04-REQ-112, 113).
	expect(starts).toBe(1);
	// Anna's page keeps watching the runs after its own (review of story 4.10): a selection that
	// the other page starts now makes her buttons wait, then act again once it ends. Three
	// requests with the pause of five seconds: longer than the five seconds between two reads.
	await other.getByRole('checkbox', { name: 'Sélectionner EXMPL.SW' }).check();
	await other.getByRole('checkbox', { name: 'Sélectionner HAND.SW' }).check();
	await other.getByRole('button', { name: 'Mettre à jour la sélection' }).click();
	await expect(all).toHaveAttribute('aria-disabled', 'true', { timeout: 10_000 });
	await expect(all).toHaveAccessibleDescription('Une mise à jour est en cours');
	await expect(said(other, 'status', outcome)).toBeVisible({ timeout: 30_000 });
	await expect(all).not.toHaveAttribute('aria-disabled', 'true', { timeout: 10_000 });
	await other.context().close();
	await expect(updateSelection).toHaveAttribute('aria-disabled', 'true');
	await expect(anna.getByRole('button', { name: 'Mise à jour en cours…' })).toHaveCount(0);
	await expectSoundPage(anna);
	// On a phone, the cards hold the box and the button.
	await anna.setViewportSize({ width: 390, height: 844 });
	const card = anna.locator('[data-card]').filter({ hasText: 'EXMPL.SW' });
	await expect(card.getByRole('checkbox', { name: /EXMPL\.SW/ })).toBeVisible();
	await expect(card.getByRole('button', { name: 'Mettre à jour EXMPL.SW' })).toBeVisible();
	expect(await anna.evaluate(() => document.documentElement.scrollWidth)).toBeLessThanOrEqual(390);
	await expectSoundPage(anna);
	await anna.setViewportSize({ width: 1280, height: 720 });

	// The log names the kinds, in French, then in English; the pause goes back to one second.
	await anna.goto('/provider');
	await expect(anna.getByRole('heading', { name: 'Mises à jour' })).toBeVisible();
	const rows = anna.getByRole('row');
	await expect(rows.nth(1).getByRole('cell').nth(1)).toHaveText(moment);
	// The other page's selection, then Anna's.
	await expect(rows.nth(1).getByRole('cell')).toHaveText([moment, moment, 'sélection', '1', /^1/, none, '3']);
	await expect(rows.nth(2).getByRole('cell')).toHaveText([moment, moment, 'sélection', '1', /^1/, none, '3']);
	await expect(rows.nth(3).getByRole('cell')).toHaveText([moment, moment, 'un titre', '0', /^1/, none, '1']);
	// Gina's update of EXMPL.SW, after "Refresh price" stored yesterday: nothing new.
	await expect(rows.nth(4).getByRole('cell')).toHaveText([moment, moment, 'un titre', '1', '0', none, '2']);
	await anna.getByLabel('Langue').selectOption('en');
	await expect(rows.nth(1).getByRole('cell').nth(2)).toHaveText('selection');
	await expect(rows.nth(3).getByRole('cell').nth(2)).toHaveText('one security');
	await expect(rows.nth(5).getByRole('cell').nth(2)).toHaveText('all securities');
	await anna.getByLabel('Language').selectOption('fr'); // as the next tests expect it
	await savePause('1');
	await anna.context().close();
});
