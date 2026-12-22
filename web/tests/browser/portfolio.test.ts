// Epic 5, story 1 — members keep the group's cash in bank accounts and correct an entry without
// erasing it. Anna (administrator) records; Rosa (read-only) and Paulo (studies), made here, see
// the page from their level. The rate of JPY comes from the stand-in, through an update of one
// security that reads the rates of the bank accounts too (E05-REQ-41).
import { expect, test, type Browser, type Page } from '@playwright/test';
import { mkdirSync } from 'node:fs';
import { choosePassword, expectSoundPage, failOnErrors, PASSWORD, signIn, speak, standInDay } from './page';

test.describe.configure({ mode: 'serial' });

let anna: Page;
let rosa: Page;
let paulo: Page;

const MOMENT = /\d\d\.\d\d\.\d{4} \d\d:\d\d/.source;
const origin = () => ({ origin: process.env.STEADYINVEST_URL! });

/** An exact amount as the page writes it, in any of the three number formats. */
function shown(value: string, currency: string): RegExp {
	const [whole = '', cents = ''] = value.split('.');
	const groups = whole.replace(/\B(?=(\d{3})+$)/g, '|').split('|');
	return new RegExp(`^\\s*-?${groups.join("[’' ,\\u202f\\u00a0]?")}[.,]${cents} ${currency}\\s*$`);
}

/** An amount the page wrote (two decimals, never below zero) plus an exact amount, as `shown` takes it. */
function plus(written: string, added: string): string {
	const digits = written.replace(/[^\d-]/g, '');
	expect(digits, written).toMatch(/^\d{3,}$/);
	const cents = (BigInt(digits) + BigInt(added.replace('.', ''))).toString().padStart(3, '0');
	return `${cents.slice(0, -2)}.${cents.slice(-2)}`;
}

async function open(browser: Browser, name: string, password = PASSWORD): Promise<Page> {
	const page = await (await browser.newContext()).newPage();
	failOnErrors(page);
	await page.goto('/');
	await signIn(page, name, password);
	if (password !== PASSWORD) await choosePassword(page, PASSWORD);
	await expect(page.getByRole('heading', { level: 1 })).toHaveText(
		new RegExp(`^(Welcome|Bienvenue), ${name}$`)
	);
	return page;
}

async function made(name: string, access_level: string): Promise<string> {
	const answer = await anna.request.post('/app/members', {
		headers: origin(),
		data: { name, access_level }
	});
	expect(answer.ok()).toBe(true);
	return (await answer.json()).temporary_password;
}

async function expectNoSidewaysScroll(page: Page) {
	const [wide, window_] = await page.evaluate(() => [
		document.documentElement.scrollWidth,
		document.documentElement.clientWidth
	]);
	expect(wide).toBeLessThanOrEqual(window_!);
}

/** Open a form of the "Record" section, fill it and send it; the sentence it gives. */
async function record(button: string, fill: () => Promise<void>, send = 'Record') {
	await anna.getByRole('button', { name: button, exact: true }).click();
	await fill();
	await anna.getByRole('button', { name: send, exact: true }).click();
	return anna.locator('[data-done]');
}

/** Answer the next question of the page, as it opens; what it asked. */
function answer(accept = true): { asked: string } {
	const said = { asked: '' };
	anna.once('dialog', (dialog) => {
		said.asked = dialog.message();
		void (accept ? dialog.accept() : dialog.dismiss());
	});
	return said;
}

/** Anna's page in English, the choice saved before any page opens. */
const english = () => speak(anna, 'en');

const account = (page: Page, name: string) => page.locator(`[data-account="${name}"]`);
const entry = (page: Page, number: number) => page.locator(`[data-entry="${number}"]`);

test.beforeAll(async ({ browser }) => {
	anna = await open(browser, 'Anna');
	rosa = await open(browser, 'Rosa', await made('Rosa', 'read_only'));
	paulo = await open(browser, 'Paulo', await made('Paulo', 'studies'));
});

// The next tests expect Anna's language and her window as they were.
test.afterEach(async () => {
	await anna.locator('header select').selectOption('fr');
	await expect(anna.getByRole('button', { name: 'Se déconnecter' })).toBeVisible();
	await anna.setViewportSize({ width: 1280, height: 720 });
});

test.afterAll(async () => {
	for (const page of [anna, rosa, paulo]) await page?.context().close();
});

test('E05-REQ-01 — "Portfolio" is in the bar of every level, which holds on one line in French', async () => {
	for (const page of [anna, rosa, paulo]) {
		await expect(
			page.getByRole('navigation').getByRole('link', { name: /^(Portfolio|Portefeuille)$/ })
		).toBeVisible();
	}
	await anna.setViewportSize({ width: 1280, height: 900 });
	await anna.getByRole('navigation').getByRole('link', { name: 'Portefeuille' }).click();
	await expect(anna.getByRole('heading', { level: 1 })).toHaveText('Portefeuille');
	const tops = await anna
		.getByRole('navigation')
		.locator('a, button')
		.evaluateAll((all) =>
			all
				.map((e) => e.getBoundingClientRect())
				.filter((r) => r.width > 0)
				.map((r) => Math.round(r.top + window.scrollY))
		);
	expect(tops.length).toBeGreaterThanOrEqual(6);
	expect(Math.max(...tops) - Math.min(...tops), `${tops}`).toBeLessThan(8);
});

test('E05-REQ-02, 03, 06, 07, 08, 10, 15, 21 — a bank account, a deposit and a withdrawal', async () => {
	await english();
	await anna.goto('/portfolio');
	await expect(anna.getByRole('heading', { level: 1 })).toHaveText('Portfolio');
	await expect(anna.locator('[data-no-account]')).toHaveText('No bank account yet.');
	// The currency cannot be changed later: it is asked again before anything is sent, and a "no"
	// sends nothing.
	await anna.getByRole('button', { name: 'New bank account' }).click();
	await anna.getByLabel('Name of the bank account').fill('UBS CHF');
	const declined = answer(false);
	await anna.getByRole('button', { name: 'Record', exact: true }).click();
	expect(declined.asked).toBe('Create the bank account UBS CHF in CHF? Its currency cannot be changed later.');
	await expect(anna.locator('[data-form="account"]')).toBeVisible();
	await anna.getByRole('button', { name: 'Close', exact: true }).click();
	await expect(anna.locator('[data-no-account]')).toBeVisible();
	// A typo of a currency is no ISO 4217 code: refused, since it could never be changed.
	await anna.getByRole('button', { name: 'New bank account' }).click();
	await anna.getByLabel('Name of the bank account').fill('UBS CHF');
	await anna.getByLabel('Currency', { exact: true }).fill('CFH');
	answer();
	await anna.getByRole('button', { name: 'Record', exact: true }).click();
	await expect(anna.locator('[data-refusal]')).toHaveText(
		'Type the ISO 4217 code of a currency in use, as three capital letters, such as CHF, EUR or USD.'
	);
	await anna.getByRole('button', { name: 'Close', exact: true }).click();
	const created = await record('New bank account', async () => {
		await anna.getByLabel('Name of the bank account').fill('UBS CHF');
		await expect(anna.getByLabel('Currency', { exact: true })).toHaveValue('CHF');
		answer();
	});
	await expect(created).toHaveText('The bank account UBS CHF is created.');
	await expect(created).toBeFocused();
	// The same name in other letters: refused under the button, nothing added.
	await anna.getByRole('button', { name: 'New bank account' }).click();
	await anna.getByLabel('Name of the bank account').fill('ubs chf');
	answer();
	await anna.getByRole('button', { name: 'Record', exact: true }).click();
	await expect(anna.locator('[data-refusal]')).toHaveText('Another bank account already has this name.');
	await anna.getByRole('button', { name: 'Close', exact: true }).click();
	await expect(anna.locator('[data-account]')).toHaveCount(1);

	// One bank account: the form names it and asks for none. Several members are open: it asks
	// who paid in.
	const deposited = await record('Deposit', async () => {
		await expect(anna.locator('[data-only-account]')).toHaveText('Bank account: UBS CHF');
		await expect(anna.getByLabel('Bank account', { exact: true })).toHaveCount(0);
		await expect(anna.getByLabel('Date')).toHaveValue(/^\d{4}-\d\d-\d\d$/);
		await anna.getByLabel('Amount in CHF').fill("10'000");
		await anna.getByLabel('Paid in by').selectOption({ label: 'Anna' });
	});
	await expect(deposited).toHaveText('Entry 1 is recorded.');
	const withdrawn = await record('Withdrawal', async () => {
		await anna.getByLabel('Amount in CHF').fill('1500');
		await anna.getByLabel('Paid to').selectOption({ label: 'Anna' });
	});
	await expect(withdrawn).toHaveText('Entry 2 is recorded.');
	await expect(account(anna, 'UBS CHF').locator('[data-cash]')).toHaveText(shown('8500.00', 'CHF'));
	await expect(account(anna, 'UBS CHF').locator('[data-cash-chf]')).toHaveText(shown('8500.00', 'CHF'));
	await expect(anna.locator('[data-total]')).toHaveText(/^\s*Total cash: /);
	await expect(anna.locator('[data-total]')).toContainText(/8.?500[.,]00 CHF/);
	// Newest first, with kind, account, amount, member, author and moment.
	const first = entry(anna, 1);
	await expect(first.locator('[data-kind]')).toHaveText('Deposit');
	await expect(first.locator('[data-amount]')).toHaveText(shown('10000.00', 'CHF'));
	await expect(first).toContainText('Paid in by Anna');
	await expect(first.locator('[data-recorded]')).toHaveText(new RegExp(`^\\s*Anna, ${MOMENT}\\s*$`));
	const rows = await anna.locator('[data-entry]').evaluateAll((all) =>
		all.map((r) => r.getAttribute('data-entry'))
	);
	expect(rows).toEqual(['2', '1']);
});

test('E05-REQ-17, 18, 21 — a correction keeps the first entry, beside its reversal and its replacement', async () => {
	await english();
	await anna.goto('/portfolio');
	await anna.getByRole('button', { name: 'Correct entry 1' }).click();
	await expect(anna.getByRole('heading', { name: 'Correct entry 1' })).toBeFocused();
	await expect(anna.getByLabel('Amount in CHF')).toHaveValue('10000.00');
	await anna.getByLabel('Amount in CHF').fill('12000');
	await anna.getByLabel('Reason', { exact: true }).fill('typing error');
	await anna.getByRole('button', { name: 'Record the correction' }).click();
	await expect(anna.locator('[data-done]')).toHaveText(
		'Entry 1 is corrected: reversal 3 and replacement 4.'
	);
	await expect(anna.locator('[data-entry]')).toHaveCount(4);
	const reversal = entry(anna, 3);
	await expect(reversal.locator('[data-kind]')).toHaveText('Reversal of entry 1, corrected');
	// The reversal says that it takes the amount back: not a second deposit.
	await expect(reversal.locator('[data-amount]')).toHaveText(/^\s*Taken back: 10.?000[.,]00 CHF\s*$/);
	await expect(reversal.locator('[data-reason]')).toHaveText('typing error');
	await expect(reversal.locator('[data-links]')).toContainText('Reverses entry 1, recorded by Anna');
	await expect(reversal.locator('[data-links]')).toContainText('Replacement: entry 4');
	await expect(entry(anna, 4).locator('[data-amount]')).toHaveText(shown('12000.00', 'CHF'));
	await expect(entry(anna, 4).locator('[data-links]')).toContainText('Replaces entry 1');
	const corrected = entry(anna, 1);
	await expect(corrected.locator('[data-amount]')).toHaveText(shown('10000.00', 'CHF'));
	await expect(corrected.locator('[data-links]')).toContainText('Corrected by entry 3, recorded by Anna');
	// Neither the corrected entry nor its reversal is corrected again.
	for (const n of [1, 3]) await expect(entry(anna, n).getByRole('button')).toHaveCount(0);
	await expect(account(anna, 'UBS CHF').locator('[data-cash]')).toHaveText(shown('10500.00', 'CHF'));

	// A cancellation asks first, and its reversal has no replacement.
	await anna.getByRole('button', { name: 'Cancel entry 2' }).click();
	await anna.getByLabel('Reason', { exact: true }).fill('paid twice');
	// The question is answered as it opens: the click returns only once it is closed.
	let asked = '';
	anna.once('dialog', (dialog) => {
		asked = dialog.message();
		void dialog.accept();
	});
	await anna.getByRole('button', { name: 'Cancel the entry' }).click();
	await expect(anna.locator('[data-done]')).toHaveText('Entry 2 is cancelled by reversal 5.');
	expect(asked).toContain('Cancel entry 2?');
	await expect(entry(anna, 5).locator('[data-kind]')).toHaveText('Reversal of entry 2, cancelled');
	await expect(account(anna, 'UBS CHF').locator('[data-cash]')).toHaveText(shown('12000.00', 'CHF'));
});

test('E05-REQ-16 — a withdrawal dated before the deposit is recorded, and the account says so', async () => {
	await english();
	await anna.goto('/portfolio');
	const done = await record('Withdrawal', async () => {
		await anna.getByLabel('Date').fill('2026-01-05');
		await anna.getByLabel('Amount in CHF').fill('2000');
		await anna.getByLabel('Paid to').selectOption({ label: 'Anna' });
	});
	await expect(done).toHaveText('Entry 6 is recorded.');
	await expect(account(anna, 'UBS CHF').locator('[data-negative]')).toHaveText(
		/^\s*⚠\s*Negative cash from 05\.01\.2026 to \d\d\.\d\d\.\d{4}\s*$/
	);
	await expect(account(anna, 'UBS CHF').locator('[data-cash]')).toHaveText(shown('10000.00', 'CHF'));
});

test('E05-REQ-41, 90 — a bank account in JPY has no rate until an update reads it', async () => {
	await english();
	await anna.goto('/portfolio');
	await record('New bank account', async () => {
		await anna.getByLabel('Name of the bank account').fill('Bank JPY');
		await anna.getByLabel('Currency', { exact: true }).fill('JPY');
		answer();
	});
	const done = await record('Deposit', async () => {
		await anna.getByLabel('Bank account', { exact: true }).selectOption({ label: 'Bank JPY (JPY)' });
		await anna.getByLabel('Amount in JPY').fill('100000');
		await anna.getByLabel('Paid in by').selectOption({ label: 'Anna' });
	});
	await expect(done).toHaveText('Entry 7 is recorded.');
	await expect(account(anna, 'Bank JPY').locator('[data-cash-chf]')).toHaveText(/^\s*no rate\s*$/);
	await expect(anna.locator('[data-left-out]')).toHaveText(
		'The total leaves out Bank JPY, which has no rate to CHF yet. The next update brings it.'
	);
	await expect(anna.locator('[data-total]')).toContainText(/10.?000[.,]00 CHF/);
	// An update of one security reads the rates of the bank accounts too.
	const update = await anna.request.post('/app/securities/update', {
		headers: origin(),
		data: { ticker: 'EXMPL.SW' },
		timeout: 60_000
	});
	expect(update.ok(), await update.text()).toBe(true);
	await expect
		.poll(
			async () => {
				await anna.reload();
				return anna.locator('[data-account="Bank JPY"] [data-cash-chf]').innerText();
			},
			{ timeout: 90_000, intervals: [2_000] }
		)
		.toContain('581');
	const chf = account(anna, 'Bank JPY').locator('[data-cash-chf]');
	await expect(chf).toContainText(/581[.,]20 CHF/);
	await expect(chf.locator('[data-rate]')).toHaveText(
		new RegExp(`^\\s*at 0[.,]005812 CHF for 1 JPY of ${standInDay(1).replaceAll('.', '\\.')}\\s*$`)
	);
	await expect(anna.locator('[data-left-out]')).toHaveCount(0);
	await expect(anna.locator('[data-total]')).toContainText(/10.?581[.,]20 CHF/);
});

test('E05-REQ-23 — a read-only member reads the portfolio, without an entry button', async () => {
	await rosa.goto('/portfolio');
	await expect(rosa.locator('[data-account]')).toHaveCount(2);
	await expect(rosa.locator('[data-entry]')).toHaveCount(7);
	await expect(rosa.locator('[data-may-not-record]')).toBeVisible();
	await expect(rosa.locator('[data-record]')).toHaveCount(0);
	// No button that changes anything: a help opens, « Show the table » shows the chart's points.
	await expect(rosa.locator('main button:not(.help):not([data-show-table])')).toHaveCount(0);
	await expect(rosa.locator('[data-show-table]')).toBeVisible();
	const refused = await rosa.request.post('/app/portfolio/entries', {
		headers: origin(),
		data: {
			key: '018f0000-0000-7000-8000-000000000001',
			entry: { kind: 'deposit', date: '2026-01-05', amount: '1' }
		}
	});
	expect([refused.status(), (await refused.json()).code]).toEqual([403, 'not_allowed']);
	// A member who works on studies has the buttons.
	await paulo.goto('/portfolio');
	await expect(paulo.locator('[data-record]')).toBeVisible();
});

test('E05-REQ-25 — on a phone the page reads as cards, with no form and no entry button', async () => {
	await english();
	await anna.setViewportSize({ width: 390, height: 900 });
	await anna.goto('/portfolio');
	await expect(anna.locator('[data-account-card="UBS CHF"]')).toBeVisible();
	await expect(anna.locator('[data-entry-card="1"]')).toBeVisible();
	await expect(anna.locator('[data-entry-card="3"]')).toContainText('Reverses entry 1, recorded by Anna');
	await expect(anna.locator('[data-record]')).toBeHidden();
	// Hidden from every reader, not only from the eye.
	await expect(
		anna.getByRole('button', { name: /^(Deposit|Withdrawal|Transfer|New bank account|Correct|Cancel|Rename)/ })
	).toHaveCount(0);
	await expect(anna.locator('main form')).toHaveCount(0);
	await expectNoSidewaysScroll(anna);
});

test('E05-REQ-26 to 38 — a buy, a refused sell and a buy at a typed rate; the holdings with their cost', async () => {
	await english();
	await anna.setViewportSize({ width: 1280, height: 900 });
	await anna.goto('/portfolio');
	await expect(anna.locator('[data-no-holding]')).toHaveText('No holding yet.');
	// E05-REQ-30 — the form proposes quantity × price plus the fees, which the member may change.
	await anna.getByRole('button', { name: 'Buy', exact: true }).click();
	await anna.getByLabel('Security', { exact: true }).fill('EXMPL.SW');
	await expect(anna.locator('[data-security-of]')).toHaveText(/Example Foods SA, quoted in CHF/);
	await anna.getByLabel('Quantity', { exact: true }).fill('10');
	await anna.getByLabel('Price in CHF').fill('90');
	await anna.getByLabel('Fees in CHF').fill('15');
	await expect(anna.getByRole('textbox', { name: 'Settled amount in CHF', exact: true })).toHaveValue(/^915[.,]00$/);
	await expect(anna.locator('[data-proposed]')).toContainText(/915[.,]00 CHF/);
	await anna.getByRole('button', { name: 'Record', exact: true }).click();
	await expect(anna.locator('[data-done]')).toHaveText('Entry 8 is recorded.');
	const holding = anna.locator('[data-holding="EXMPL.SW"]');
	await expect(holding.locator('[data-quantity]')).toContainText('10');
	await expect(holding.locator('[data-average]')).toHaveText(shown('91.50', 'CHF'));
	await expect(holding.locator('[data-cost-chf]')).toHaveText(shown('915.00', 'CHF'));
	await expect(entry(anna, 8).locator('[data-kind]')).toHaveText('Buy');
	await expect(entry(anna, 8).locator('[data-trade]')).toContainText('10 EXMPL.SW at 90 CHF');

	// E05-REQ-31, 32 — from the JPY account: the rate that the settled amount implies is shown;
	// that account holds none of the shares, so the sell is refused with what it held.
	await anna.getByRole('button', { name: 'Sell', exact: true }).click();
	await anna.getByLabel('Bank account', { exact: true }).selectOption({ label: 'Bank JPY (JPY)' });
	await anna.getByLabel('Security', { exact: true }).fill('EXMPL.SW');
	await anna.getByLabel('Quantity', { exact: true }).fill('5');
	await anna.getByLabel('Price in CHF').fill('100');
	await anna.getByLabel('Fees in JPY').fill('0');
	await anna.getByRole('textbox', { name: 'Settled amount in JPY', exact: true }).fill('86000');
	await expect(anna.locator('[data-implied-rate]')).toHaveText(
		/^\s*Exchange rate implied: 172[.,]0000 JPY for 1 CHF\. Check it against the bank's statement\.\s*$/
	);
	await expect(anna.locator('[data-rate-kept]')).toContainText('Rate to CHF kept:');
	await anna.getByRole('button', { name: 'Record', exact: true }).click();
	await expect(anna.locator('[data-refusal]')).toHaveText(
		/^The bank account would have fewer than zero shares on \d\d\.\d\d\.\d{4}: it had 0 that day\.$/
	);
	await anna.getByRole('button', { name: 'Close', exact: true }).click();

	// E05-REQ-36 — dated before any stored rate of JPY: the rate is asked and kept as typed.
	await anna.locator('header select').selectOption('fr');
	await anna.getByRole('button', { name: 'Achat', exact: true }).click();
	await anna.getByLabel('Compte bancaire', { exact: true }).selectOption({ label: 'Bank JPY (JPY)' });
	await anna.getByLabel('Date').fill('2026-01-05');
	await anna.getByLabel('Titre', { exact: true }).fill('EXMPL.SW');
	await anna.getByLabel('Quantité', { exact: true }).fill('5');
	await anna.getByLabel('Cours en CHF', { exact: true }).fill('100');
	await anna.getByRole('textbox', { name: 'Montant réglé en JPY', exact: true }).fill('80000');
	const typed = anna.getByRole('textbox', { name: 'Cours en CHF de 1 JPY le 05.01.2026', exact: true });
	await expect(typed).toBeVisible();
	await typed.fill('0.00625');
	await anna.getByRole('button', { name: 'Enregistrer', exact: true }).click();
	await expect(anna.locator('[data-done]')).toHaveText("L'écriture 9 est enregistrée.");
	await expect(entry(anna, 9).locator('[data-trade]').nth(1)).toHaveText(/Cours en CHF 0[.,]00625, saisi/);
	// E05-REQ-38 — one line, the sum and each bank account's quantity; 915 + 80,000 × 0.00625.
	await expect(holding.locator('[data-quantity]')).toContainText('15');
	await expect(holding.locator('[data-held-in]')).toHaveText([/UBS CHF : 10/, /Bank JPY : 5/]);
	await expect(holding.locator('[data-cost-chf]')).toHaveText(shown('1415.00', 'CHF'));
	// E05-REQ-36, 37 — a correction keeps the typed rate: the server asks for it again, prefilled.
	await anna.getByRole('button', { name: "Corriger l'écriture 9" }).click();
	const again = anna.getByRole('textbox', { name: 'Cours en CHF de 1 JPY le 05.01.2026', exact: true });
	await expect(again).toHaveValue(/^0[.,]00625$/);
	await anna.getByLabel('Cours en CHF', { exact: true }).fill('101');
	await anna.getByLabel('Raison', { exact: true }).fill('cours');
	await anna.getByRole('button', { name: 'Enregistrer la correction' }).click();
	await expect(anna.locator('[data-done]')).toHaveText(
		"L'écriture 9 est corrigée : contre-passation 10 et remplacement 11."
	);
	await expect(entry(anna, 11).locator('[data-trade]').nth(1)).toHaveText(/Cours en CHF 0[.,]00625, saisi/);
	await expect(holding.locator('[data-cost-chf]')).toHaveText(shown('1415.00', 'CHF'));

	// On a phone, the holdings are cards, without a trade button.
	await anna.setViewportSize({ width: 390, height: 900 });
	await expect(anna.locator('[data-holding-card="EXMPL.SW"]')).toBeVisible();
	await expect(anna.getByRole('button', { name: /^(Achat|Vente)$/ })).toHaveCount(0);
	await expectNoSidewaysScroll(anna);
});

test('E05-REQ-42, 43, 44 — opening balances: a holding at its typed cost and cash from two contributors', async () => {
	await english();
	await anna.setViewportSize({ width: 1280, height: 900 });
	await anna.goto('/portfolio');
	const holding = anna.locator('[data-holding="EXMPL.SW"]');
	const cash = account(anna, 'UBS CHF').locator('[data-cash]');
	const before = (await cash.textContent())?.trim() ?? '';
	// E05-REQ-42 — 50 shares at CHF 4,000: the quote currency is CHF, so the cost is asked once.
	await anna.getByRole('button', { name: 'Opening holding', exact: true }).click();
	await expect(anna.locator('[data-opening-hint]')).toContainText('An opening balance records');
	await anna.getByLabel('Bank account', { exact: true }).selectOption({ label: 'UBS CHF (CHF)' });
	await anna.getByLabel('Date').fill('2026-01-01');
	await anna.getByLabel('Security', { exact: true }).fill('EXMPL.SW');
	await expect(anna.locator('[data-security-of]')).toHaveText(/Example Foods SA, quoted in CHF/);
	await expect(anna.getByRole('textbox', { name: /^Total cost in/ })).toHaveCount(1);
	await anna.getByLabel('Quantity', { exact: true }).fill('50');
	await anna.getByRole('textbox', { name: 'Total cost in CHF', exact: true }).fill('4000');
	await anna.getByRole('button', { name: 'Record', exact: true }).click();
	await expect(anna.locator('[data-done]')).toHaveText('Entry 12 is recorded.');
	// E05-REQ-44 — marked as an opening balance; no cash moved.
	await expect(entry(anna, 12).locator('[data-kind]')).toContainText('Opening holding');
	await expect(entry(anna, 12).locator('[data-opening]')).toHaveText('opening balance');
	await expect(entry(anna, 12).locator('[data-trade]')).toHaveText('50 EXMPL.SW, no cash moved');
	await expect(holding.locator('[data-quantity]')).toContainText('65');
	// 915 + 500 + 4,000.
	await expect(holding.locator('[data-cost-chf]')).toHaveText(shown('5415.00', 'CHF'));
	await expect(cash).toHaveText(before);

	// E05-REQ-43 — three open members: opening cash names its contributor, one entry each.
	for (const [sum, name, number] of [
		['1345.60', 'Anna', 13],
		['1000.00', 'Paulo', 14]
	] as const) {
		await anna.getByRole('button', { name: 'Opening cash', exact: true }).click();
		await expect(anna.locator('[data-opening-contributor]')).toBeVisible();
		await anna.getByLabel('Bank account', { exact: true }).selectOption({ label: 'UBS CHF (CHF)' });
		await anna.getByLabel('Amount in CHF').fill(sum);
		await anna.getByLabel('Paid in by', { exact: true }).selectOption({ label: name });
		await anna.getByRole('button', { name: 'Record', exact: true }).click();
		await expect(anna.locator('[data-done]')).toHaveText(`Entry ${number} is recorded.`);
		await expect(entry(anna, number).locator('[data-kind]')).toContainText('Opening cash');
		await expect(entry(anna, number).locator('[data-opening]')).toHaveText('opening balance');
		await expect(entry(anna, number).locator('[data-amount]')).toHaveText(shown(sum, 'CHF'));
		await expect(entry(anna, number)).toContainText(`Paid in by ${name}`);
	}
	// 1,345.60 + 1,000.00 more than before, to the centime.
	await expect(cash).toHaveText(shown(plus(before, '2345.60'), 'CHF'));
	// In French, the mark reads « solde d'ouverture ».
	await anna.locator('header select').selectOption('fr');
	await expect(entry(anna, 12).locator('[data-opening]')).toHaveText("solde d'ouverture");
	await expect(entry(anna, 12).locator('[data-kind]')).toContainText("Position d'ouverture");
});

test('E05-REQ-46 to 55 — each holding with its close, value, gain, weight and zone; an incomplete total says why', async () => {
	await english();
	await anna.setViewportSize({ width: 1280, height: 900 });
	await anna.goto('/portfolio');
	const holding = anna.locator('[data-holding="EXMPL.SW"]');
	// E05-REQ-50 — the latest close of the update, with the date of its session, not stale.
	const sessions = [standInDay(0), standInDay(1), standInDay(2)].map((d) => d.replaceAll('.', '\\.')).join('|');
	await expect(holding.locator('[data-close]')).toHaveText(new RegExp(`^\\s*1\\d\\d[.,]\\d\\d CHF\\s*(${sessions})\\s*$`));
	// E05-REQ-46, 47 — the value in CHF; the gain with its sign and its word, never a colour alone.
	await expect(holding.locator('[data-value]')).toContainText(/\d[.,]\d\d CHF/);
	await expect(holding.locator('[data-gain]')).toHaveText(/^\s*[+-]?[\d’' ,.\u202f\u00a0]+ CHF \((gain|loss|neither gain nor loss)\)\s*$/);
	await expect(holding.locator('[data-weight]')).toHaveText(/^\s*\d+[.,]\d %\s*$/);
	// E05-REQ-53 — the zone as the studies list reads it, « — » without a validation.
	await expect(holding.locator('[data-zone]')).not.toBeEmpty();
	await expect(anna.locator('[data-total-value]')).toContainText(/\d[.,]\d\d CHF/);
	await expect(anna.locator('[data-total-cost]')).toHaveText(shown('5415.00', 'CHF'));
	// E05-REQ-55 — by weight first; each column sorts, with `aria-sort` on the header in force.
	const header = (name: string) => anna.getByRole('columnheader', { name });
	await expect(anna.locator('th[data-column="weight"]')).toHaveAttribute('aria-sort', 'descending');
	await anna.getByRole('button', { name: 'Unrealised gain', exact: true }).click();
	await expect(anna.locator('th[data-column="gain_chf"]')).toHaveAttribute('aria-sort', 'descending');
	await expect(anna.locator('th[data-column="weight"]')).toHaveAttribute('aria-sort', 'none');
	await anna.getByRole('button', { name: 'Symbol', exact: true }).click();
	await expect(anna.locator('th[data-column="symbol"]')).toHaveAttribute('aria-sort', 'ascending');
	await expect(header('Symbol')).toBeVisible();
	await anna.getByRole('button', { name: /^Weight/ }).click();

	// E05-REQ-52 — cash in a currency that no update brings a rate for: named, and the
	// totals and the weights marked incomplete, in words.
	await record('New bank account', async () => {
		await anna.getByLabel('Name of the bank account').fill('Bank SEK');
		await anna.getByLabel('Currency', { exact: true }).fill('SEK');
		answer();
	});
	// A bank account without cash needs no rate: only cash in SEK makes the total incomplete.
	await expect(anna.locator('[data-incomplete] [data-cause="no_rate"]')).toHaveCount(0);
	await record('Deposit', async () => {
		await anna.getByLabel('Bank account', { exact: true }).selectOption({ label: 'Bank SEK (SEK)' });
		await anna.getByLabel('Amount in SEK').fill('1000');
		await anna.getByLabel('Paid in by').selectOption({ label: 'Anna' });
	});
	await expect(anna.locator('[data-incomplete] [data-cause="no_rate"]')).toHaveText(
		'No rate of SEK to CHF yet, so Bank SEK is left out'
	);
	await expect(anna.getByRole('heading', { name: 'Value of the portfolio (incomplete)' })).toBeVisible();
	await expect(anna.locator('th[data-column="weight"]')).toContainText('Weight (incomplete)');
	await anna.locator('header select').selectOption('fr');
	await expect(anna.locator('[data-incomplete] [data-cause="no_rate"]')).toHaveText(
		'Pas encore de cours de SEK en CHF, Bank SEK est donc laissé de côté'
	);
	await expect(holding.locator('[data-gain]')).toHaveText(/\((gain|perte|ni gain ni perte)\)\s*$/);

	// On a phone, a card with the value, the gain, the weight and the zone.
	await anna.setViewportSize({ width: 390, height: 900 });
	const card = anna.locator('[data-holding-card="EXMPL.SW"]');
	for (const part of ['[data-card-value]', '[data-card-gain]', '[data-card-weight]', '[data-card-zone]']) {
		await expect(card.locator(part)).toBeVisible();
	}
	await expectNoSidewaysScroll(anna);
});

test('E05-REQ-93, 99 to 104 — the gain or loss now, the time-weighted return, and the chart of value and contributions', async () => {
	await english();
	await anna.setViewportSize({ width: 1280, height: 900 });
	await anna.goto('/portfolio');
	// E05-REQ-104 — at the top, before the totals: the gain or loss with its sign and its word, and
	// the close it rests on; the SEK cash without a rate makes the value, and so the gain, incomplete.
	const gain = anna.locator('[data-gain-now]');
	await expect(anna.locator('#gain-now-title')).toHaveText('Portfolio gain or loss (incomplete)');
	await expect(anna.locator('[data-gain-amount]')).toHaveText(
		/^\s*[+-]?[\d’' ,.\u202f\u00a0]+[.,]\d\d CHF \((gain|loss|neither gain nor loss)\)\s*$/
	);
	await expect(anna.locator('[data-gain-session]')).toHaveText(/^\s*as of the close of \d\d\.\d\d\.\d{4}\s*$/);
	await expect(anna.locator('[data-gain-incomplete]')).toBeVisible();
	const tops = await Promise.all(
		[gain, anna.locator('[data-totals]')].map(async (l) => (await l.boundingBox())!.y)
	);
	expect(tops[0]!).toBeLessThan(tops[1]!);
	// E05-REQ-103 — the return since the first entry, cumulative or a year too, said in words; or,
	// when every period has a point that leaves an amount out (cash in JPY or SEK without a rate on
	// its day), no return, each period named as left out.
	await expect(anna.locator('[data-return-since], [data-return-none]')).toHaveText(
		/^\s*(Since \d\d\.\d\d\.\d{4}: [+-][\d’' ,.\u202f\u00a0]+[.,]\d\d %, cumulative(, that is [+-][\d’' ,.\u202f\u00a0]+[.,]\d\d % a year)?( \((incomplete|provisional)\))?|No return yet: it rests on two points at least that have a value\.)\s*$/
	);
	await expect(anna.locator('[data-return-causes] [data-cause="no_rate"]').first()).toBeVisible();
	await expect(anna.locator('[data-return-weeks]')).toHaveText(
		/^\s*Over the last 52 weeks(: not yet, the history is shorter|: none, every period of them is left out|, since \d\d\.\d\d\.\d{4}: [+-].+ %, cumulative.*)\s*$/
	);

	// E05-REQ-93, 99 — a point each Friday and today; its name gives the first and the last point.
	const chart = anna.locator('[data-chart]');
	await expect(chart).toHaveAttribute(
		'aria-label',
		/^Value and contributions over time, from \d\d\.\d\d\.\d{4}: market value .+ CHF, cumulative net contributions .+ CHF to \d\d\.\d\d\.\d{4}: market value .+ CHF, cumulative net contributions .+ CHF$/
	);
	const points = chart.locator('[data-point]');
	const count = await points.count();
	expect(count).toBeGreaterThan(2);
	// Told apart without colour: a solid line with round points, a dashed line with square points.
	const dash = (selector: string) =>
		chart.locator(selector).first().evaluate((e) => getComputedStyle(e).strokeDasharray);
	expect(await dash('path.value')).toBe('none');
	expect(await dash('path.contributions')).not.toBe('none');
	await expect(points.first().locator('circle, path.mark')).toHaveCount(1);
	await expect(points.first().locator('rect.contribution')).toHaveCount(1);
	await expect(anna.locator('[data-chart-legend]')).toContainText('solid line, round points: market value, cash included');
	await expect(anna.locator('[data-chart-legend]')).toContainText('dashed line, square points: cumulative net contributions');
	await expect(anna.locator('[data-chart-legend]')).toContainText('hollow point: incomplete');
	// The SEK cash makes the latest point incomplete: hollow.
	await expect(points.last()).toHaveAttribute('data-incomplete', 'true');
	await expect(points.last().locator('circle.hollow')).toHaveCount(1);
	// One stop for the keyboard, on the latest point; the arrow keys move; the tooltip follows.
	await expect(chart.locator('[data-point][tabindex="0"]')).toHaveCount(1);
	await points.last().focus();
	const tooltip = anna.locator('[data-tooltip]');
	const last = (await points.last().getAttribute('data-point'))!;
	await expect(tooltip).toContainText(last.split('-').reverse().join('.'));
	await expect(tooltip).toContainText('Portfolio gain or loss:');
	await anna.keyboard.press('ArrowLeft');
	await expect(points.nth(count - 2)).toBeFocused();
	const before = (await points.nth(count - 2).getAttribute('data-point'))!;
	await expect(tooltip).toContainText(before.split('-').reverse().join('.'));
	await expect(points.nth(count - 2)).toHaveAttribute('aria-label', /market value .+ CHF, cumulative net contributions .+ CHF, portfolio gain or loss/);
	// Hover reaches a point too.
	await points.first().hover();
	const first = (await points.first().getAttribute('data-point'))!;
	await expect(tooltip).toContainText(first.split('-').reverse().join('.'));

	// E05-REQ-100 — the same points as a table, with their causes.
	await anna.getByRole('button', { name: 'Show the table', exact: true }).click();
	const table = anna.locator('[data-chart-table]');
	await expect(table.locator('tbody tr')).toHaveCount(count);
	const row = table.locator(`[data-row="${last}"]`);
	await expect(row.locator('[data-cell="value"]')).toHaveText(/[.,]\d\d CHF$/);
	await expect(row.locator('[data-cell="contributions"]')).toHaveText(/[.,]\d\d CHF$/);
	await expect(row.locator('[data-cell="difference"]')).toHaveText(/ CHF \((gain|loss|neither gain nor loss)\)$/);
	await expect(row.locator('[data-cell="causes"]')).toContainText('No rate of SEK to CHF yet');
	await expect(anna.getByRole('button', { name: 'Hide the table', exact: true })).toHaveAttribute('aria-expanded', 'true');

	// E05-REQ-102 — the words in French.
	await anna.locator('header select').selectOption('fr');
	await expect(anna.locator('#gain-now-title')).toHaveText('Gain ou perte du portefeuille (incomplet)');
	await expect(anna.locator('[data-value-chart] h2 > span').first()).toHaveText('Valeur et apports au fil du temps');
	await expect(anna.locator('[data-chart-legend]')).toContainText('trait tireté, points carrés : apports nets cumulés');
	await expect(anna.getByRole('heading', { name: 'Rendement pondéré dans le temps' })).toBeVisible();
	await expect(anna.locator('[data-return-weeks]')).toContainText('Sur les 52 dernières semaines');
	await expect(anna.locator('body')).not.toContainText(/performance/i);

	// E05-REQ-101 — on a phone: the chart at the page's width, the table by its button, no entry.
	await anna.setViewportSize({ width: 390, height: 900 });
	await expect(chart).toBeVisible();
	const box = (await chart.boundingBox())!;
	expect(box.width).toBeLessThanOrEqual(390);
	expect(box.width).toBeGreaterThan(300);
	await expect(anna.getByRole('button', { name: 'Masquer le tableau', exact: true })).toBeVisible();
	await expectNoSidewaysScroll(anna);
});

test('the page reads in both languages at 1280 px and on a phone', async () => {
	const shots = process.env.SCREENSHOT_DIR;
	if (shots) mkdirSync(shots, { recursive: true });
	for (const [language, title] of [
		['en', 'Portfolio'],
		['fr', 'Portefeuille']
	] as const) {
		await speak(anna, language);
		await anna.goto('/portfolio');
		await expect(anna.getByRole('heading', { level: 1 })).toHaveText(title);
		await expect(anna.locator('[data-account]').first()).toBeAttached();
		for (const width of [1280, 390]) {
			await anna.setViewportSize({ width, height: 900 });
			await expectNoSidewaysScroll(anna);
			await expectSoundPage(anna);
			if (shots) {
				await anna.screenshot({ path: `${shots}/portfolio-${language}-${width}.png`, fullPage: true });
			}
		}
	}
	// A form open, for the rules of accessibility too.
	await anna.setViewportSize({ width: 1280, height: 900 });
	await anna.getByRole('button', { name: 'Virement', exact: true }).click();
	await expect(anna.getByLabel('Compte bancaire de départ')).toBeVisible();
	await expectSoundPage(anna);
	await anna.getByRole('button', { name: 'Fermer', exact: true }).click();
});
