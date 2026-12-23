<!-- Epic 5, story 1 — the group's one portfolio: its bank accounts, each in one currency, with their
     cash in that currency and in CHF; deposits, withdrawals and transfers; and the correction or
     cancellation of an entry by a reversal that keeps it, listed with the entry it reverses and its
     replacement. Every value comes from the server, which calculates them all (AD-10); the page
     only writes them. Every member reads the page; a member who works on studies changes it, on a
     wide screen only (screens, section 3: no entry from a phone). A button that a level never has
     is hidden. Story 2 adds buys and sells and the holdings, with their average cost in the quote
     currency and their cost in CHF at the rate of each purchase; the trade form asks the server
     for the settled amount it proposes, the rate the settled amount implies and the rate to CHF
     (AD-10), and a held security's waiting split is decided here as on the watchlist. Story 3 adds
     the opening balances of a group that starts with holdings and cash: an opening holding with
     its total cost in the quote currency and in CHF, which moves no cash, and opening cash, one
     entry per contributor; the entries list marks both "opening balance". Story 4 adds each
     holding's latest close with its date, its market value and unrealised gain in CHF and in the
     quote currency, its weight in the whole portfolio, cash included, and the zone of its study's
     latest validation as the studies list reads it; the totals in CHF; and an incomplete total
     that names each cause. The server calculates every one of these values; the page only orders
     the holdings by them, by weight unless the member sorts another column. -->
<script lang="ts">
	import { onMount, untrack } from 'svelte';
	import Button from '#lib/Button.svelte';
	import * as server from '#lib/commands.ts';
	import { typedNumber } from '#lib/decimal.ts';
	import Help from '#lib/Help.svelte';
	import WaitingSplits from '#lib/WaitingSplits.svelte';
	import ValueChart from './ValueChart.svelte';
	import {
		HOLDING_SORT_KEY,
		closeTypedText,
		nextHoldingSort,
		readHoldingSort,
		sortedHoldings,
		zonePriceText,
		type HoldingColumn,
		type HoldingSort
	} from '#lib/holdings.ts';
	import { session } from '#lib/session.svelte.ts';
	import { amount, language, numberFormat, shortDay, shortMoment, t } from '#lib/text.svelte.ts';
	import { splitNames, zoneNowText } from '#lib/verdict.ts';

	let found = $state<server.Portfolio | null>(null);
	/** A refusal of the reading of the page. */
	let refusal = $state<server.Refusal | null>(null);
	/** What the last change did, said in the status slot. */
	let done = $state<string | null>(null);

	/** The form open now: one at a time. Its command key stays the same while the member sends it
	 * again after a refusal or a lost answer, so that the server records it once (E05-REQ-22). */
	type Open =
		| { mode: 'account'; key: string }
		| { mode: 'rename'; key: string; account: server.BankAccount }
		| { mode: 'entry'; key: string; kind: server.EntryKind }
		| { mode: 'correct'; key: string; entry: server.PortfolioEntry }
		| { mode: 'cancel'; key: string; entry: server.PortfolioEntry }
		| { mode: 'stop'; key: string; removeKey: string; holding: server.Holding };
	let open = $state<Open | null>(null);
	let sending = $state(false);
	let formRefusal = $state<server.Refusal | null>(null);

	// The fields of the open form.
	let name = $state('');
	let currency = $state('CHF');
	let date = $state('');
	let account = $state('');
	let sum = $state('');
	let toAccount = $state('');
	let toSum = $state('');
	let member = $state('');
	let reason = $state('');
	// The fields of a buy or a sell (story 2).
	let security = $state('');
	let quantity = $state('');
	let price = $state('');
	let fees = $state('');
	let rateTyped = $state('');
	// The fields of an opening holding (story 3).
	let cost = $state('');
	let costChf = $state('');
	// The fields of a dividend, a fee or other income (story 5).
	let incomeCurrency = $state('');
	let gross = $state('');
	let withheld = $state('');
	let country = $state('');
	let exDate = $state('');
	let description = $state('');
	let refund = $state(false);
	let refunds = $state('');
	/** The member changed the country or the dividend's currency: the proposal no longer replaces
	 * it (E05-REQ-58). */
	let countryTouched = $state(false);
	let incomeCurrencyTouched = $state(false);
	/** The member changed the settled amount: the proposal no longer replaces it (E05-REQ-30). */
	let settledTouched = $state(false);
	// The field of a trailing stop (story 6), and what the server says it would give.
	let stopPercentage = $state('');
	let stopPreview = $state<server.StopPreview | null>(null);
	/** What the server says of the trade being typed. */
	let preview = $state<server.TradePreview | null>(null);
	/** The quote currency of the security last named, as the server last told it: a failed
	 * preview leaves it as it was, so the form keeps its fields. */
	let quoted = $state<{ security: string; currency: string } | null>(null);

	const zone = Intl.DateTimeFormat().resolvedOptions().timeZone;
	/** The entries that move one bank account's cash. */
	const SIMPLE: server.CashKind[] = ['deposit', 'withdrawal'];
	const TRADES: server.TradeKind[] = ['buy', 'sell'];
	const isTrade = (k: string | null | undefined): k is server.TradeKind => k === 'buy' || k === 'sell';
	/** The entries that name a security: a buy, a sell, an opening holding. */
	const namesSecurity = (k: string | null | undefined) => isTrade(k) || k === 'opening_holding';
	/** A dividend, a fee and other income (story 5). */
	const INCOMES: server.IncomeKind[] = ['dividend', 'fee', 'other_income'];
	/** The entries whose form the server previews: a security, or a dividend's rate and country. */
	const previewed = (k: string | null | undefined) => namesSecurity(k) || k === 'dividend';
	/** The opening balances (story 3). */
	const OPENINGS = ['opening_holding', 'opening_cash'] as const;
	const isOpening = (k: string) => k === 'opening_holding' || k === 'opening_cash';
	/** The key of a kind in the texts: `opening_cash` is `opening-cash`. */
	const kindKey = (k: string) => k.replaceAll('_', '-');
	/** The currencies offered as the currency of a new bank account; the server takes any active
	 * ISO 4217 code (E05-REQ-04). */
	const COMMON_CURRENCIES = ['CHF', 'EUR', 'USD', 'GBP', 'JPY', 'CAD', 'AUD', 'SEK', 'NOK', 'DKK', 'HKD', 'SGD'];
	const focus = (box: HTMLElement) => box.focus();

	async function read() {
		found = await server.readPortfolio();
	}

	onMount(() => {
		holdingSort = readHoldingSort(sessionStorage.getItem(HOLDING_SORT_KEY));
		void session.attempt(read).then((r) => (refusal = r));
	});

	/** E05-REQ-55 — the holdings by weight, highest first, or by the column the member chose, kept
	 * for the browser session as on the studies list. */
	let holdingSort = $state<HoldingSort>(readHoldingSort(null));
	const holdings = $derived(found ? sortedHoldings(found.holdings, holdingSort, language()) : []);
	function chooseHolding(column: HoldingColumn) {
		holdingSort = nextHoldingSort(holdingSort, column);
		sessionStorage.setItem(HOLDING_SORT_KEY, JSON.stringify(holdingSort));
	}

	/** A gain with its sign and its word, never by colour alone (E05-REQ-47). */
	function gainText(value: string | null, kind: server.GainKind | null, code: string): string {
		if (value == null || kind == null) return t('study-none');
		const signed = kind === 'gain' ? `+${amount(value)}` : amount(value);
		return t('portfolio-gain-of', { amount: `${signed} ${code}`, word: t(`portfolio-gain-${kind}`) });
	}

	/** The latest close with the date of its session, « (stale) » beside a stale one (E05-REQ-50). */
	function closeDate(h: server.Holding): string {
		if (!h.close) return '';
		const date = shortDay(h.close.session);
		return h.close.stale ? t('studies-price-date-stale', { date }) : date;
	}

	/** The zone of the latest validation at the latest price, as the studies list says it; « — »
	 * without one (E05-REQ-53). */
	const zoneText = (h: server.Holding) =>
		h.zone?.position ? zoneNowText(h.zone.position, h.zone.provisional, h.zone.split_waiting) : t('study-none');

	const percent = (value: string | null) => (value == null ? t('study-none') : t('portfolio-weight-of', { weight: amount(value) }));

	/** A cause of an incomplete total, in words (E05-REQ-52). */
	function causeText(c: server.IncompleteCause): string {
		switch (c.cause) {
			case 'no_price':
				return t('portfolio-incomplete-no-price', { symbol: c.symbol });
			case 'stale_price':
				return t('portfolio-incomplete-stale-price', { symbol: c.symbol, date: shortDay(c.session) });
			case 'price_currency':
				return t('portfolio-incomplete-price-currency', { symbol: c.symbol, currency: c.currency });
			case 'no_rate':
				return t('portfolio-incomplete-no-rate', { currency: c.currency, of: c.of.join(', ') });
			case 'stale_rate':
				return t('portfolio-incomplete-stale-rate', {
					currency: c.currency,
					date: shortDay(c.session),
					of: c.of.join(', ')
				});
			case 'split_waiting':
				return t('portfolio-incomplete-split-waiting', { symbol: c.symbol });
			case 'not_calculated':
				return t('portfolio-incomplete-not-calculated', { symbol: c.symbol });
			case 'negative_day':
				return t('portfolio-incomplete-negative-day', { symbol: c.symbol, date: shortDay(c.date) });
			case 'no_weight':
				return t('portfolio-incomplete-no-weight');
			case 'no_contribution_rate':
				return t('portfolio-incomplete-no-contribution-rate', { currency: c.currency, date: shortDay(c.date) });
		}
	}

	/** A rate in percent with its sign (E05-REQ-103): « +15.00 ». */
	const rateText = (value: string) => (value.startsWith('-') ? amount(value) : `+${amount(value)}`);

	/** E05-REQ-103 — a time-weighted return in words, cumulative or a year too, with its marks. */
	function returnText(r: server.TimeWeightedReturn, weeks: boolean): string {
		const values = { date: shortDay(r.from), rate: rateText(r.cumulative) };
		const text = weeks
			? t('portfolio-twr-weeks', values)
			: r.annualised != null
				? t('portfolio-twr-since-annualised', { ...values, annual: rateText(r.annualised) })
				: t('portfolio-twr-since', values);
		const marks = [
			r.provisional ? t('portfolio-twr-marked-provisional') : null,
			r.incomplete && !r.provisional ? t('portfolio-twr-marked-incomplete') : null
		].filter((m) => m !== null);
		return [text, ...marks].join(' ');
	}

	/** The columns of the holdings: the header's words, its help, and whether it holds numbers. */
	const holdingColumns = $derived<{ column: HoldingColumn; label: string; help?: string; numeric?: boolean }[]>([
		{ column: 'symbol', label: t('portfolio-col-symbol') },
		{ column: 'company', label: t('portfolio-col-company') },
		{ column: 'quantity', label: t('portfolio-col-quantity'), numeric: true },
		{ column: 'average', label: t('portfolio-col-average'), help: 'help-portfolio-average', numeric: true },
		{ column: 'cost_chf', label: t('portfolio-col-cost-chf'), help: 'help-portfolio-cost-chf', numeric: true },
		{ column: 'close', label: t('portfolio-col-close'), help: 'help-portfolio-close', numeric: true },
		{ column: 'value_chf', label: t('portfolio-col-value'), help: 'help-portfolio-value', numeric: true },
		{ column: 'gain_chf', label: t('portfolio-col-gain'), help: 'help-portfolio-gain', numeric: true },
		{ column: 'dividends_chf', label: t('portfolio-col-dividends'), help: 'help-portfolio-dividends', numeric: true },
		{
			column: 'weight',
			label: found?.totals.incomplete ? t('portfolio-col-weight-incomplete') : t('portfolio-col-weight'),
			help: 'help-portfolio-weight',
			numeric: true
		},
		{ column: 'zone', label: t('portfolio-col-zone'), help: 'help-portfolio-zone' },
		{ column: 'stop', label: t('portfolio-col-stop'), help: 'help-portfolio-stop' }
	]);

	/** E05-REQ-74, 75, 76 — a holding's trailing stop in words, every value from the server: its
	 * percentage, its level, the distance and the fall to it, or that the close is at or below it,
	 * never by colour alone; the club's rule, not part of the NAIC method. */
	function stopLines(h: server.Holding): { text: string; strong?: boolean; data: string }[] {
		const s = h.stop;
		if (!s) return [];
		const lines: { text: string; strong?: boolean; data: string }[] = [
			{ text: t('portfolio-stop-line', { percentage: amount(s.percentage) }), data: 'stop-percentage' }
		];
		if (s.provisional) {
			lines.push({ text: t('portfolio-stop-provisional'), strong: true, data: 'stop-provisional' });
		} else if (s.level == null || s.close == null) {
			lines.push({ text: t('portfolio-stop-no-close'), strong: true, data: 'stop-no-close' });
		} else {
			lines.push({ text: t('portfolio-stop-level', { level: money(s.level, h.quote_currency) }), data: 'stop-level' });
			if (s.reached)
				lines.push({
					text: t('portfolio-stop-reached', {
						close: money(s.close.close, h.quote_currency),
						level: money(s.level, h.quote_currency)
					}),
					strong: true,
					data: 'stop-reached'
				});
			else if (s.distance != null)
				lines.push({ text: t('portfolio-stop-distance', { distance: amount(s.distance) }), data: 'stop-distance' });
			if (s.fall_chf != null && !s.reached)
				lines.push({ text: t('portfolio-stop-fall', { amount: money(s.fall_chf, 'CHF') }), data: 'stop-fall' });
			if (s.highest)
				lines.push({
					text: t('portfolio-stop-highest', {
						close: money(s.highest.close, h.quote_currency),
						date: shortDay(s.highest.session)
					}),
					data: 'stop-highest'
				});
		}
		lines.push({ text: t('portfolio-stop-rule'), data: 'stop-rule' });
		return lines;
	}

	/** An amount with its currency, in the member's number format. */
	const money = (value: string, code: string) => `${amount(value)} ${code}`;

	const accountOf = (id: string) => found?.accounts.find((a) => a.id === id) ?? null;

	/** The kind of the form: that of a new entry, or of the entry corrected. */
	const kind = $derived<server.EntryKind | null>(
		open?.mode === 'entry' ? open.kind : open?.mode === 'correct' ? (open.entry.kind as server.EntryKind) : null
	);
	/** Between two accounts of one currency, what leaves arrives: one amount is enough (E05-REQ-14). */
	const oneCurrency = $derived(
		kind === 'transfer' &&
			account !== '' &&
			toAccount !== '' &&
			accountOf(account)?.currency === accountOf(toAccount)?.currency
	);

	function start(next: Open) {
		done = null;
		formRefusal = null;
		open = next;
		const today = found?.today ?? '';
		name = next.mode === 'rename' ? next.account.name : '';
		currency = 'CHF';
		reason = '';
		const first = found?.accounts[0]?.id ?? '';
		preview = null;
		quoted = null;
		stopPercentage = next.mode === 'stop' && next.holding.stop ? amount(next.holding.stop.percentage) : '';
		stopPreview = null;
		const trade = next.mode === 'correct' ? next.entry.money.trade : null;
		security = trade?.security.symbol ?? '';
		quantity = trade?.quantity ?? '';
		price = trade?.price ?? '';
		fees = trade?.fees ?? '';
		rateTyped = trade?.rate?.typed ? trade.rate.rate : '';
		cost = trade?.cost ?? '';
		costChf = trade?.cost_chf ?? '';
		const income = next.mode === 'correct' ? next.entry.money.income : null;
		if (income?.security) security = income.security.symbol;
		if (income?.rate?.typed) rateTyped = income.rate.rate;
		incomeCurrency = income?.currency ?? '';
		gross = income?.gross ?? '';
		withheld = income?.withheld ?? '';
		country = income?.country ?? '';
		exDate = income?.ex_date ?? '';
		description = income?.description ?? '';
		refund = income?.refund ?? false;
		refunds = income?.refunds?.id ?? '';
		countryTouched = next.mode === 'correct';
		incomeCurrencyTouched = next.mode === 'correct';
		settledTouched = next.mode === 'correct';
		if (next.mode === 'correct') {
			const m = next.entry.money;
			date = m.date;
			account = m.account?.id ?? '';
			sum = m.amount ?? '';
			toAccount = m.to_account?.id ?? '';
			toSum = m.to_amount ?? '';
			member = m.member?.id ?? '';
		} else {
			date = today;
			account = first;
			sum = '';
			toAccount = found?.accounts.find((a) => a.id !== first)?.id ?? '';
			toSum = '';
			member = found?.only_member ?? '';
		}
	}

	function close() {
		open = null;
		formRefusal = null;
	}

	/** The amount as the server reads it; as typed when it is no number, which the server refuses. */
	const exact = (text: string) => typedNumber(text, numberFormat() === 'comma') ?? text.trim();

	/** The quote currency of the security typed, when the server has told it. */
	const quoteCurrency = $derived(
		quoted?.security === security.trim().toUpperCase() ? quoted.currency : null
	);
	/** An opening holding quoted in CHF has one cost: the form asks it once. */
	const oneCost = $derived(kind === 'opening_holding' && quoteCurrency === 'CHF');

	function entryOfForm(k: server.EntryKind): server.SentEntry {
		const entry: server.SentEntry = { kind: k, date, amount: exact(sum) };
		const several = (found?.accounts.length ?? 0) > 1;
		if (k === 'opening_holding') {
			// No cash moves: no amount, fees or rate (E05-REQ-42).
			entry.amount = '';
			if (several || open?.mode === 'correct') entry.bank_account = account;
			entry.security = security.trim().toUpperCase();
			entry.quantity = exact(quantity);
			entry.cost = exact(cost);
			// Quoted in CHF, the cost is sent once: the server, which reads the quote currency
			// itself, takes it as the cost in CHF. Otherwise the cost in CHF goes too. Should the
			// form be wrong about the currency, the server refuses: a missing cost in CHF for a
			// security quoted elsewhere, two different costs for one quoted in CHF.
			if (!untrack(() => oneCost)) entry.cost_chf = exact(costChf);
		} else if (isTrade(k)) {
			if (several || open?.mode === 'correct') entry.bank_account = account;
			entry.security = security.trim().toUpperCase();
			entry.quantity = exact(quantity);
			entry.price = exact(price);
			entry.fees = exact(fees);
			// The typed rate goes only where the server said that no stored rate applies; before its
			// answer, none goes, and a correction keeps the rate of the entry it replaces.
			const needed = untrack(() => preview?.rate_needed ?? false);
			if (needed && rateTyped.trim() !== '') entry.rate = exact(rateTyped);
		} else if (k === 'dividend') {
			if (several || open?.mode === 'correct') entry.bank_account = account;
			entry.security = security.trim().toUpperCase();
			if (incomeCurrency.trim() !== '') entry.currency = incomeCurrency.trim().toUpperCase();
			entry.gross = exact(gross);
			entry.withheld = exact(withheld);
			entry.country = country.trim().toUpperCase();
			if (exDate !== '') entry.ex_date = exDate;
			const needed = untrack(() => preview?.rate_needed ?? false);
			if (needed && rateTyped.trim() !== '') entry.rate = exact(rateTyped);
		} else if (k === 'fee' || k === 'other_income') {
			if (several || open?.mode === 'correct') entry.bank_account = account;
			entry.description = description;
			if (k === 'other_income' && refund) {
				entry.refund = true;
				entry.country = country.trim().toUpperCase();
				if (refunds !== '') entry.refunds = refunds;
			}
		} else if (k === 'transfer') {
			entry.bank_account = account;
			entry.to_bank_account = toAccount;
			entry.to_amount = oneCurrency ? exact(sum) : exact(toSum);
		} else {
			if (several || open?.mode === 'correct') entry.bank_account = account;
			if (member !== '') entry.member = member;
		}
		return entry;
	}

	// While a buy or a sell is typed, the server says what the form shows (E05-REQ-30, 31, 35, 36).
	// The effect follows the typed fields only, never the answer it writes; only the answer to the
	// latest question is shown, so a late answer never overwrites a newer one.
	let asked = 0;
	$effect(() => {
		if (!open || !previewed(kind)) return;
		const sent = entryOfForm(kind);
		if (open.mode === 'correct') sent.corrects = open.entry.id;
		const question = ++asked;
		const timer = setTimeout(async () => {
			let seen: server.TradePreview | null = null;
			let answered = false;
			try {
				seen = await server.previewTrade(sent);
				answered = true;
			} catch {
				seen = null;
			}
			if (question !== asked) return;
			preview = seen;
			if (answered)
				quoted = seen?.quote_currency
					? { security: sent.security ?? '', currency: seen.quote_currency }
					: null;
			if (seen?.proposed_amount && !untrack(() => settledTouched))
				sum = amount(seen.proposed_amount);
			// E05-REQ-58 — a dividend: the country of the exchange and the quote currency, proposed
			// until the member changes them.
			if (sent.kind === 'dividend' && seen) {
				if (!untrack(() => countryTouched)) country = seen.country ?? '';
				if (seen.quote_currency && !untrack(() => incomeCurrencyTouched)) incomeCurrency = seen.quote_currency;
			}
		}, 250);
		return () => clearTimeout(timer);
	});

	// E05-REQ-71 — while a stop's percentage is typed, the server says the level it would give,
	// and whether it lowers the level of the stop that stands; the latest answer only.
	let stopAsked = 0;
	$effect(() => {
		if (open?.mode !== 'stop') return;
		const symbol = open.holding.symbol;
		const typed = exact(stopPercentage);
		const question = ++stopAsked;
		if (typed === '') {
			stopPreview = null;
			return;
		}
		const timer = setTimeout(async () => {
			let seen: server.StopPreview | null = null;
			try {
				seen = await server.previewStop(symbol, typed);
			} catch {
				seen = null;
			}
			if (question === stopAsked) stopPreview = seen;
		}, 250);
		return () => clearTimeout(timer);
	});

	/** E05-REQ-72 — the stop of the holding of the open form removed, after the member confirms. */
	async function removeOpenStop() {
		const o = open;
		if (o?.mode !== 'stop' || sending) return;
		if (!confirm(t('portfolio-stop-remove-question', { symbol: o.holding.symbol }))) return;
		sending = true;
		formRefusal = null;
		let recorded: server.Recorded | null = null;
		formRefusal = await session.attempt(async () => {
			recorded = await server.removeStop(o.removeKey, o.holding.symbol);
		});
		sending = false;
		if (recorded) {
			const said = t('portfolio-stop-removed', {
				number: (recorded as server.Recorded).entries[0] ?? 0,
				symbol: o.holding.symbol
			});
			open = null;
			refusal = await session.attempt(read);
			done = said;
		}
	}

	/** The sentence of what a change recorded. */
	function recordedText(o: Open, recorded: server.Recorded): string {
		switch (o.mode) {
			case 'account':
				return t('portfolio-account-created', { name: name.trim() });
			case 'rename':
				return t('portfolio-account-renamed', { name: name.trim() });
			case 'entry':
				return t('portfolio-entry-recorded', { number: recorded.entries[0] ?? 0 });
			case 'correct':
				return t('portfolio-entry-corrected', {
					number: o.entry.number,
					reversal: recorded.entries[0] ?? 0,
					replacement: recorded.entries[1] ?? 0
				});
			case 'cancel':
				return t('portfolio-entry-cancelled', {
					number: o.entry.number,
					reversal: recorded.entries[0] ?? 0
				});
			case 'stop':
				return t('portfolio-stop-saved', {
					number: recorded.entries[0] ?? 0,
					symbol: o.holding.symbol,
					percentage: amount(exact(stopPercentage))
				});
		}
	}

	async function submit(event: SubmitEvent) {
		event.preventDefault();
		const o = open;
		if (!o || sending) return;
		if (o.mode === 'cancel' && !confirm(t('portfolio-cancel-question', { number: o.entry.number })))
			return;
		// The currency of a bank account never changes: the member confirms it first.
		const code = currency.trim().toUpperCase();
		if (o.mode === 'account' && !confirm(t('portfolio-currency-question', { name: name.trim(), currency: code })))
			return;
		sending = true;
		formRefusal = null;
		let recorded: server.Recorded | null = null;
		const send = (confirmArchived: boolean) =>
			session.attempt(async () => {
				switch (o.mode) {
					case 'account':
						recorded = await server.createBankAccount(o.key, name, code);
						break;
					case 'rename':
						recorded = await server.renameBankAccount(o.key, o.account.id, name);
						break;
					case 'entry':
						recorded = await server.recordEntry(o.key, entryOfForm(o.kind), confirmArchived);
						break;
					case 'correct':
						recorded = await server.correctEntry(
							o.key,
							o.entry.id,
							reason,
							entryOfForm(o.entry.kind as server.EntryKind),
							confirmArchived
						);
						break;
					case 'cancel':
						recorded = await server.cancelEntry(o.key, o.entry.id, reason, confirmArchived);
						break;
					case 'stop':
						recorded = await server.setStop(o.key, o.holding.symbol, exact(stopPercentage));
						break;
				}
			});
		formRefusal = await send(false);
		// E03-REQ-197 — the entry makes held a security whose study is archived: nothing is recorded
		// before the member confirms that it brings the study back; the same command key goes again.
		if (formRefusal?.code === 'study_archived_confirm') {
			const symbols = String(formRefusal.params.symbols ?? '');
			formRefusal = confirm(t('portfolio-archived-question', { symbols })) ? await send(true) : null;
		}
		sending = false;
		if (recorded) {
			const said = recordedText(o, recorded);
			open = null;
			refusal = await session.attempt(read);
			done = said;
		}
	}

	/** The dividends that a withholding refund may name: those that stand, newest first. */
	const dividendsForRefund = $derived(
		(found?.entries ?? []).filter((e) => e.kind === 'dividend' && !e.reversed_by)
	);
	const dividendChoice = (e: server.PortfolioEntry) =>
		t('portfolio-refund-dividend-choice', {
			number: e.number,
			symbol: e.money.income?.security?.symbol ?? '',
			date: shortDay(e.money.date)
		});

	/** The words of the kind of an entry. */
	const kindText = (e: server.PortfolioEntry) =>
		e.kind === 'reversal'
			? t(e.replacement ? 'portfolio-kind-reversal-correction' : 'portfolio-kind-reversal-cancel', {
					number: e.reverses?.number ?? 0
				})
			: t(`portfolio-kind-${kindKey(e.kind)}`);

	/** What an entry moves, in words: a reversal says that it takes back what its entry moved, so
	 * that its row is not read as a second movement. */
	const entryAmountText = (e: server.PortfolioEntry) =>
		e.stop
			? stopEntryText(e)
			: e.kind === 'reversal'
				? t('portfolio-taken-back', { amount: amountText(e.money) })
				: amountText(e.money);

	function amountText(m: server.Money): string {
		// An opening holding moves no cash: its typed costs stand in its amount's place.
		if (m.kind === 'opening_holding' && m.trade?.cost && m.trade.cost_chf)
			return t('portfolio-opening-costs', {
				cost: money(m.trade.cost, m.trade.quote_currency),
				chf: money(m.trade.cost_chf, 'CHF')
			});
		if (m.amount == null || !m.account) return '—';
		if (m.kind === 'transfer' && m.to_account && m.to_amount)
			return t('portfolio-transfer-amounts', {
				leaving: money(m.amount, m.account.currency),
				arriving: money(m.to_amount, m.to_account.currency)
			});
		return money(m.amount, m.account.currency);
	}

	/** What a dividend, a fee or other income says beyond its amount: the security, gross, tax
	 * withheld and its country, the ex-dividend date and the rate to CHF it keeps; what a fee or
	 * other income is for, and a withholding refund's country and dividend. */
	function incomeText(m: server.Money): string[] {
		const i = m.income;
		if (!i) return [];
		const said: string[] = [];
		if (i.security && i.gross && i.withheld && i.currency)
			said.push(
				t('portfolio-dividend-line', {
					symbol: i.security.symbol,
					gross: money(i.gross, i.currency),
					withheld: money(i.withheld, i.currency),
					country: i.country ?? ''
				})
			);
		if (i.ex_date) said.push(t('portfolio-ex-date-is', { date: shortDay(i.ex_date) }));
		if (i.rate)
			said.push(
				i.rate.typed || !i.rate.session
					? t('portfolio-trade-rate-typed', { rate: amount(i.rate.rate) })
					: t('portfolio-trade-rate', { rate: amount(i.rate.rate), date: shortDay(i.rate.session) })
			);
		if (i.description) said.push(i.description);
		if (i.refund)
			said.push(
				i.refunds
					? t('portfolio-refund-of', { country: i.country ?? '', number: i.refunds.number })
					: t('portfolio-refund-line', { country: i.country ?? '' })
			);
		return said;
	}

	/** What a buy or a sell says beyond its settled amount: quantity, security, price, fees, and
	 * the rate to CHF it keeps. */
	function tradeText(m: server.Money): string[] {
		if (m.income) return incomeText(m);
		const tr = m.trade;
		if (!tr) return [];
		if (tr.price == null || tr.fees == null)
			return [t('portfolio-opening-line', { quantity: amount(tr.quantity), symbol: tr.security.symbol })];
		const said = [
			t('portfolio-trade-line', {
				quantity: amount(tr.quantity),
				symbol: tr.security.symbol,
				price: amount(tr.price),
				quote: tr.quote_currency,
				fees: money(tr.fees, m.account?.currency ?? '')
			})
		];
		if (tr.rate)
			said.push(
				tr.rate.typed || !tr.rate.session
					? t('portfolio-trade-rate-typed', { rate: amount(tr.rate.rate) })
					: t('portfolio-trade-rate', { rate: amount(tr.rate.rate), date: shortDay(tr.rate.session) })
			);
		return said;
	}

	function accountText(m: server.Money): string {
		if (!m.account) return '—';
		return m.kind === 'transfer' && m.to_account
			? t('portfolio-transfer-accounts', { from: m.account.name, to: m.to_account.name })
			: m.account.name;
	}

	/** E05-REQ-77 — what an entry of a trailing stop did: set, changed or removed, with its
	 * security and percentage. */
	function stopEntryText(e: server.PortfolioEntry): string {
		const s = e.stop;
		if (!s) return '';
		return t(`portfolio-stop-entry-${s.act ?? (s.percentage == null ? 'removed' : 'set')}`, {
			symbol: s.security.symbol,
			percentage: s.percentage == null ? '' : amount(s.percentage)
		});
	}

	function memberText(m: server.Money): string {
		if (!m.member) return '—';
		return t(m.kind === 'withdrawal' ? 'portfolio-paid-to' : 'portfolio-paid-by', {
			name: m.member.name
		});
	}

	/** What links an entry to the others: the entry it reverses, its replacement, its reversal. */
	function links(e: server.PortfolioEntry): string[] {
		const said: string[] = [];
		if (e.reverses)
			said.push(t('portfolio-reverses', { number: e.reverses.number, name: e.reverses.author }));
		if (e.replacement) said.push(t('portfolio-replaced-by', { number: e.replacement.number }));
		if (e.replaces) said.push(t('portfolio-replaces', { number: e.replaces.number }));
		if (e.reversed_by)
			said.push(
				t(e.reversed_by.corrected ? 'portfolio-corrected-by' : 'portfolio-cancelled-by', {
					number: e.reversed_by.number,
					name: e.reversed_by.author
				})
			);
		return said;
	}

	/** Whether the entry can still be corrected or cancelled. */
	const changeable = (e: server.PortfolioEntry) =>
		e.kind !== 'reversal' && !e.stop && !e.reversed_by;

	function negativeText(a: server.BankAccount): string {
		if (!a.negative) return '';
		return a.negative.until
			? t('portfolio-negative-from-to', {
					from: shortDay(a.negative.from),
					until: shortDay(a.negative.until)
				})
			: t('portfolio-negative-since', { from: shortDay(a.negative.from) });
	}

	/** Why a button cannot act now; `null` while it can. */
	const reason_ = () => (sending ? t('button-reason-wait') : null);

	const formTitle = $derived.by(() => {
		if (!open) return '';
		switch (open.mode) {
			case 'account':
				return t('portfolio-new-account');
			case 'rename':
				return t('portfolio-rename-title', { name: open.account.name });
			case 'entry':
				return t(`portfolio-new-${kindKey(open.kind)}`);
			case 'correct':
				return t('portfolio-correct-title', { number: open.entry.number });
			case 'cancel':
				return t('portfolio-cancel-title', { number: open.entry.number });
			case 'stop':
				return t('portfolio-stop-title', { symbol: open.holding.symbol });
		}
	});
</script>

<svelte:head><title>{t('portfolio-title')} · {t('app-name')}</title></svelte:head>

<div class="flex flex-wrap items-baseline gap-x-4 gap-y-1">
	<h1 class="text-2xl font-semibold">{t('portfolio-title')}</h1>
	<a href="/glossary" class="text-sm underline underline-offset-4" data-glossary>{t('glossary-link')}</a>
</div>

<div role="alert">
	{#if refusal}
		{#key refusal}
			<p tabindex="-1" {@attach focus} class="mt-4 rounded bg-error-soft px-3 py-2 text-sm text-error">
				{refusal.text()}
			</p>
		{/key}
	{/if}
</div>
<div role="status">
	{#if done}
		{#key done}
			<p
				tabindex="-1"
				{@attach focus}
				class="mt-4 rounded border border-primary bg-white px-4 py-3 text-sm font-medium wrap-anywhere"
				data-done
			>
				{done}
			</p>
		{/key}
	{/if}
</div>

{#if found}
	<p class="mt-4 max-w-2xl">{t('portfolio-explanation')}</p>
	{#if !found.may_record}
		<p class="mt-2 max-w-2xl text-sm text-muted" data-may-not-record>{t('portfolio-may-not-record')}</p>
	{/if}

	{#if found.history.gain}
		{@const gain = found.history.gain}
		<!-- E05-REQ-104 — at the top: the portfolio gain or loss now, value minus contributions, with
		     its sign and its word, the close it rests on and the change since the day before with a
		     close; marked as the totals are. E05-REQ-103 — the time-weighted return beside it. -->
		<section aria-labelledby="gain-now-title" class="mt-6" data-gain-now>
			<!-- The section is named by the title alone, not by the help beside it. -->
			<h2 class="flex items-center gap-1 text-lg font-semibold">
				<span id="gain-now-title"
					>{gain.provisional
						? t('portfolio-gain-now-title-provisional')
						: gain.incomplete
							? t('portfolio-gain-now-title-incomplete')
							: t('portfolio-gain-now-title')}</span
				><Help label={t('portfolio-gain-now-title')} key="help-portfolio-gain-now" />
			</h2>
			<p class="mt-2 text-xl font-semibold" data-gain-amount>{gainText(gain.gain_chf, gain.kind, 'CHF')}</p>
			<p class="text-sm text-muted" data-gain-session>
				{gain.session ? t('portfolio-gain-now-at', { date: shortDay(gain.session) }) : t('portfolio-gain-now-no-close')}
			</p>
			<dl class="mt-2 grid w-fit grid-cols-[auto_auto] gap-x-6 gap-y-1 text-sm">
				<dt>{t('portfolio-gain-now-value')}</dt>
				<dd class="text-right whitespace-nowrap" data-gain-value>{money(gain.value_chf, 'CHF')}</dd>
				<dt>{t('portfolio-gain-now-contributions')}</dt>
				<dd class="text-right whitespace-nowrap" data-gain-contributions>{money(gain.contributions_chf, 'CHF')}</dd>
				{#if gain.previous && gain.change_withheld}
					<!-- A provisional day, or one that leaves an amount out, against a complete one
					     would read the amount left out as a fall: « — » and why (INV-6). -->
					<dt>{t('portfolio-gain-now-change', { date: shortDay(gain.previous) })}</dt>
					<dd class="text-right" data-gain-change data-withheld={gain.change_withheld}>
						{t(`portfolio-gain-now-change-withheld-${gain.change_withheld.replace('_', '-')}`, {
							date: shortDay(gain.previous)
						})}
					</dd>
				{:else if gain.previous && gain.change_chf != null}
					<dt>{t('portfolio-gain-now-change', { date: shortDay(gain.previous) })}</dt>
					<dd class="text-right whitespace-nowrap" data-gain-change>
						{gainText(gain.change_chf, gain.change_kind, 'CHF')}
						{#if gain.previous_incomplete}
							<span class="text-muted">· {t('portfolio-gain-now-change-incomplete', { date: shortDay(gain.previous) })}</span>
						{/if}
					</dd>
				{/if}
			</dl>
			{#if gain.incomplete}
				<p class="mt-1 max-w-2xl text-sm" data-gain-incomplete>
					<span aria-hidden="true">⚠</span>
					{t('portfolio-gain-now-incomplete')}
				</p>
			{/if}
			<h3 class="mt-4 flex items-center gap-1 font-semibold">
				{t('portfolio-twr-title')}<Help label={t('portfolio-twr-title')} key="help-portfolio-return" />
			</h3>
			<ul class="mt-1 text-sm" data-returns>
				{#if found.history.since_start}
					<li data-return-since>{returnText(found.history.since_start, false)}</li>
				{:else}
					<li data-return-none>{t('portfolio-twr-none')}</li>
				{/if}
				<li data-return-weeks>
					{found.history.last_52_weeks
						? returnText(found.history.last_52_weeks, true)
						: found.history.last_52_weeks_none === 'no_period'
							? t('portfolio-twr-weeks-none')
							: t('portfolio-twr-weeks-short')}
				</li>
			</ul>
			<!-- The periods left out and the causes, of the rate since the start: those of the last
			     52 weeks are among them. -->
			{#if found.history.since_start}
				{@const r = found.history.since_start}
				{#if r.skipped.length > 0}
					<ul class="mt-1 max-w-2xl text-sm text-muted" data-return-skipped>
						{#each r.skipped as s (s.from)}
							<li>
								{t(`portfolio-twr-skipped-${s.why.replace('_', '-')}`, {
									from: shortDay(s.from),
									to: shortDay(s.to)
								})}
							</li>
						{/each}
					</ul>
				{/if}
			{/if}
			{#if found.history.rate_causes.length > 0}
				<div class="mt-2 max-w-2xl rounded border border-line bg-white px-4 py-3 text-sm" data-return-causes>
					<p class="font-medium"><span aria-hidden="true">⚠</span>{t('portfolio-twr-causes')}</p>
					<ul class="mt-1 list-disc pl-5">
						{#each found.history.rate_causes as c, i (i)}
							<li data-cause={c.cause}>{causeText(c)}</li>
						{/each}
					</ul>
				</div>
			{/if}
		</section>
	{/if}

	{#if found.accounts.length > 0 || found.holdings.length > 0}
		<!-- E05-REQ-49, 52 — the totals in CHF, each a sum of what is known; an incomplete total says
		     so in words beside its title and names each cause below, never by colour alone. -->
		<section aria-labelledby="totals-title" class="mt-8" data-totals>
			<h2 id="totals-title" class="text-lg font-semibold">
				{found.totals.incomplete ? t('portfolio-totals-title-incomplete') : t('portfolio-totals-title')}
			</h2>
			<dl class="mt-3 grid w-fit grid-cols-[auto_auto] gap-x-6 gap-y-1 text-sm">
				<dt class="font-medium">{t('portfolio-total-value')}</dt>
				<dd class="text-right font-medium whitespace-nowrap" data-total-value>{money(found.totals.value_chf, 'CHF')}</dd>
				<dt>{t('portfolio-total-holdings-value')}</dt>
				<dd class="text-right whitespace-nowrap" data-total-holdings>{money(found.totals.holdings_value_chf, 'CHF')}</dd>
				<dt>{t('portfolio-total-cost')}</dt>
				<dd class="text-right whitespace-nowrap" data-total-cost>{money(found.totals.cost_chf, 'CHF')}</dd>
				{#if found.totals.valued_cost_chf !== found.totals.cost_chf}
					<dt>{t('portfolio-total-valued-cost')}</dt>
					<dd class="text-right whitespace-nowrap" data-total-valued-cost>
						{money(found.totals.valued_cost_chf, 'CHF')}
					</dd>
				{/if}
				<dt>{t('portfolio-total-gain')}</dt>
				<dd class="text-right whitespace-nowrap" data-total-gain>
					{gainText(found.totals.gain_chf, found.totals.gain_chf_kind, 'CHF')}
				</dd>
				<dt>{t('portfolio-total-cash')}</dt>
				<dd class="text-right whitespace-nowrap" data-total-cash>
					{money(found.totals.cash_chf, 'CHF')}
					{#if found.totals.cash_weight != null}
						<span class="text-muted">· {t('portfolio-cash-weight', { weight: percent(found.totals.cash_weight) })}</span>
					{/if}
				</dd>
			</dl>
			{#if found.incomplete.length > 0}
				<div class="mt-3 max-w-2xl rounded border border-line bg-white px-4 py-3 text-sm" data-incomplete>
					<p class="flex items-center gap-1 font-medium">
						<span aria-hidden="true">⚠</span>{t('portfolio-incomplete-intro')}<Help
							label={t('portfolio-incomplete')}
							key="help-portfolio-incomplete"
						/>
					</p>
					<ul class="mt-1 list-disc pl-5">
						{#each found.incomplete as c, i (i)}
							<li data-cause={c.cause}>{causeText(c)}</li>
						{/each}
					</ul>
				</div>
			{/if}
		</section>
	{/if}

	{#if found.history.points.length > 0}
		<ValueChart points={found.history.points} {causeText} />
	{/if}

	<section aria-labelledby="cash-title" class="mt-8">
		<h2 id="cash-title" class="text-lg font-semibold">{t('portfolio-cash-title')}</h2>
		{#if found.accounts.length === 0}
			<p class="mt-2" data-no-account>{t('portfolio-no-account')}</p>
		{:else}
			<!-- On a phone, each account is a card; wider, a table (screens, section 3). -->
			<ul class="mt-3 space-y-3 sm:hidden" aria-label={t('portfolio-cash-title')}>
				{#each found.accounts as a (a.id)}
					<li class="rounded-lg border border-line bg-white px-4 py-3" data-account-card={a.name}>
						<p class="font-medium wrap-anywhere">{a.name}</p>
						<p class="text-sm">{money(a.cash, a.currency)}</p>
						<p class="text-sm text-muted">
							{a.cash_chf == null ? t('portfolio-no-rate') : money(a.cash_chf, 'CHF')}
						</p>
						{#if a.negative}
							<p class="text-sm font-medium" data-negative>
								<span aria-hidden="true">⚠ </span>{negativeText(a)}
							</p>
						{/if}
					</li>
				{/each}
			</ul>
			<div class="mt-3 overflow-x-auto max-sm:hidden">
				<table class="w-full rounded-lg border border-line bg-white text-left text-sm">
					<thead class="border-b border-line">
						<tr>
							<th scope="col" class="px-3 py-2">
								<span class="inline-flex items-center gap-1"
									>{t('portfolio-bank-account')}<Help
										label={t('portfolio-bank-account')}
										key="help-portfolio-bank-account"
									/></span
								>
							</th>
							<th scope="col" class="px-3 py-2">{t('portfolio-currency')}</th>
							<th scope="col" class="px-3 py-2 text-right">{t('portfolio-cash')}</th>
							<th scope="col" class="px-3 py-2 text-right">
								<span class="inline-flex items-center gap-1"
									>{t('portfolio-cash-chf')}<Help label={t('portfolio-cash-chf')} key="help-portfolio-cash-chf" /></span
								>
							</th>
							<th scope="col" class="px-3 py-2">
								<span class="inline-flex items-center gap-1"
									>{t('portfolio-state')}<Help label={t('portfolio-state')} key="help-portfolio-negative" /></span
								>
							</th>
							{#if found.may_record}
								<th scope="col" class="px-3 py-2"><span class="sr-only">{t('portfolio-rename')}</span></th>
							{/if}
						</tr>
					</thead>
					<tbody>
						{#each found.accounts as a (a.id)}
							<tr class="border-b border-line last:border-0" data-account={a.name}>
								<th scope="row" class="px-3 py-2 font-medium wrap-anywhere">
									{a.name}
									{#if a.names.length > 1}
										<details class="font-normal">
											<summary class="w-fit cursor-pointer text-xs text-primary">{t('portfolio-names')}</summary>
											<ul class="mt-1 text-xs text-muted" data-names>
												{#each a.names as n, i (i)}
													<li>{t('portfolio-named-by', { name: n.name, by: n.by, date: shortMoment(n.at) })}</li>
												{/each}
											</ul>
										</details>
									{/if}
								</th>
								<td class="px-3 py-2">{a.currency}</td>
								<td class="px-3 py-2 text-right whitespace-nowrap" data-cash>{money(a.cash, a.currency)}</td>
								<td class="px-3 py-2 text-right" data-cash-chf>
									{#if a.cash_chf == null}
										<span class="font-medium">{t('portfolio-no-rate')}</span>
									{:else}
										<span class="whitespace-nowrap">{money(a.cash_chf, 'CHF')}</span>
										{#if a.rate}
											<span class="block text-xs text-muted" data-rate
												>{t('portfolio-rate-of', {
													rate: amount(a.rate.rate),
													currency: a.currency,
													date: shortDay(a.rate.session)
												})}</span
											>
										{/if}
									{/if}
								</td>
								<td class="px-3 py-2" data-negative>
									{#if a.negative}
										<span class="font-medium"><span aria-hidden="true">⚠ </span>{negativeText(a)}</span>
									{:else}
										<span class="text-muted">—</span>
									{/if}
								</td>
								{#if found.may_record}
									<td class="px-3 py-2 text-right">
										<Button
											label={t('portfolio-rename')}
											ariaLabel={t('portfolio-rename-of', { name: a.name })}
											reason={reason_()}
											onclick={() => start({ mode: 'rename', key: server.commandKey(), account: a })}
											class="px-3 py-1 text-sm"
										/>
									</td>
								{/if}
							</tr>
						{/each}
					</tbody>
				</table>
			</div>
			<p class="mt-3 font-medium" data-total>
				{t('portfolio-total-chf', { total: money(found.total_chf, 'CHF') })}
			</p>
			{#if found.left_out.length > 0}
				<p class="mt-1 text-sm" data-left-out>
					{t('portfolio-total-leaves-out', {
						names: found.left_out.join(', '),
						count: found.left_out.length
					})}
				</p>
			{/if}
		{/if}
	</section>


	<section aria-labelledby="holdings-title" class="mt-8">
		<h2 id="holdings-title" class="text-lg font-semibold">{t('portfolio-holdings-title')}</h2>
		{#if found.holdings.length === 0}
			<p class="mt-2" data-no-holding>{t('portfolio-no-holding')}</p>
		{:else}
			<!-- On a phone, each holding is a card, to read only, in the server's order: by weight
			     (screens, section 3; owner: no phone work beyond reading). -->
			<ul class="mt-3 space-y-3 sm:hidden" aria-label={t('portfolio-holdings-title')}>
				{#each found.holdings as h (`${h.symbol} ${h.quote_currency}`)}
					<li class="rounded-lg border border-line bg-white px-4 py-3 text-sm" data-holding-card={h.symbol}>
						<p class="font-medium">{h.symbol}{h.company ? ` · ${h.company}` : ''}</p>
						<p>{t('portfolio-col-quantity')} : {amount(h.quantity)}</p>
						<p>{t('portfolio-col-average')} : {money(h.average, h.quote_currency)}</p>
						<p>{t('portfolio-col-cost-chf')} : {money(h.cost_chf, 'CHF')}</p>
						<p data-card-value>
							{t('portfolio-col-value')} : {h.value_chf == null ? t('study-none') : money(h.value_chf, 'CHF')}
						</p>
						<p data-card-gain>{t('portfolio-col-gain')} : {gainText(h.gain_chf, h.gain_chf_kind, 'CHF')}</p>
						<p data-card-dividends>
							{t('portfolio-col-dividends')} : {h.dividends_chf == null ? t('study-none') : money(h.dividends_chf, 'CHF')}
						</p>
						<p data-card-weight>{t('portfolio-col-weight')} : {percent(h.weight)}</p>
						{#if h.close && h.close.typed_by != null}
							<p class="font-medium" data-card-close-typed>
								{t('portfolio-col-close')} : {money(h.close.close, h.quote_currency)}, {closeTypedText(h.close.typed_by)}
							</p>
						{/if}
						<p data-card-zone>
							{t('portfolio-col-zone')} : {zoneText(h)}{#if zonePriceText(h)}, {zonePriceText(h)}{/if}
						</p>
						{#if h.stop}
							<div data-card-stop>
								<p>{t('portfolio-col-stop')} :</p>
								{#each stopLines(h) as l (l.data)}
									<p class={l.strong ? 'font-medium' : l.data === 'stop-rule' ? 'text-muted' : ''} data-stop-line={l.data}>
										{#if l.data === 'stop-reached'}<span aria-hidden="true">⚠ </span>{/if}{l.text}
									</p>
								{/each}
							</div>
						{/if}
						{#if h.provisional}
							<p class="font-medium" data-provisional>
								<span aria-hidden="true">⚠ </span>{t(`portfolio-provisional-${kindKey(h.provisional)}`)}
							</p>
						{/if}
						{#if h.negative_day}
							<p class="font-medium" data-negative-day>
								<span aria-hidden="true">⚠ </span>{t('portfolio-negative-day', { date: shortDay(h.negative_day) })}
							</p>
						{/if}
						{#if h.not_calculated}
							<p class="font-medium" data-not-calculated>
								<span aria-hidden="true">⚠ </span>{t('portfolio-not-calculated')}
							</p>
						{/if}
						{#if h.open_splits.length > 0}
							<WaitingSplits splits={h.open_splits} owner={h.symbol} {read} />
						{/if}
					</li>
				{/each}
			</ul>
			<div class="mt-3 overflow-x-auto max-sm:hidden lg:mx-[min(0px,calc(50%_-_min(44rem,50vw_-_1.5rem)))]">
				<table class="w-full rounded-lg border border-line bg-white text-left text-sm" data-holdings-table>
					<thead class="border-b border-line">
						<tr>
							<!-- E05-REQ-55 — a sort button inside each header and `aria-sort` on the header
							     in force, as on the studies list; the arrow and the help on a second row. -->
							{#each holdingColumns as c (c.column)}
								<th
									scope="col"
									class={['px-1.5 py-2 align-bottom', c.numeric && 'text-right']}
									aria-sort={holdingSort.column === c.column ? holdingSort.direction : 'none'}
									data-column={c.column}
								>
									<span class={['flex flex-col gap-1', c.numeric ? 'items-end' : 'items-start']}>
										<Button
											class="px-1.5 py-0.5 font-semibold {c.numeric ? 'text-right' : 'text-left'}"
											label={c.label}
											onclick={() => chooseHolding(c.column)}
										/>
										<span
											class={['flex h-6 items-center gap-1 [&_[data-help]]:ml-0!', c.numeric && 'flex-row-reverse']}
										>
											{#if holdingSort.column === c.column}<span
													class="px-1 text-sm text-primary"
													aria-hidden="true"
													data-sort-arrow>{holdingSort.direction === 'ascending' ? '▲' : '▼'}</span
												>{/if}
											{#if c.help}<Help label={c.label} key={c.help} />{/if}
										</span>
									</span>
								</th>
							{/each}
						</tr>
					</thead>
					<tbody>
						{#each holdings as h (`${h.symbol} ${h.quote_currency}`)}
							<tr class="border-b border-line align-top last:border-0" data-holding={h.symbol}>
								<th scope="row" class="px-1.5 py-2 font-medium">{h.symbol}</th>
								<td class="px-1.5 py-2 wrap-anywhere">
									{h.company ?? '—'}
									{#if h.open_splits.length > 0}
										<WaitingSplits splits={h.open_splits} owner={h.symbol} {read} />
									{/if}
								</td>
								<td class="px-1.5 py-2 text-right whitespace-nowrap" data-quantity>
									{amount(h.quantity)}
									{#if found.accounts.length > 1}
										{#each h.accounts as a (a.id)}
											<span class="block text-xs text-muted" data-held-in
												>{t('portfolio-held-in', { name: a.name, quantity: amount(a.quantity) })}</span
											>
										{/each}
									{/if}
								</td>
								<td class="px-1.5 py-2 text-right whitespace-nowrap" data-average>{money(h.average, h.quote_currency)}</td>
								<td class="px-1.5 py-2 text-right whitespace-nowrap" data-cost-chf>
									{money(h.cost_chf, 'CHF')}
									{#if h.quote_currency !== 'CHF'}
										<span class="block text-xs text-muted" data-cost>{money(h.cost, h.quote_currency)}</span>
									{/if}
								</td>
								<td class="px-1.5 py-2 text-right whitespace-nowrap" data-close>
									{#if h.close}
										{money(h.close.close, h.quote_currency)}
										<span class={['block text-xs', h.close.stale ? 'font-medium' : 'text-muted']} data-close-date
											>{closeDate(h)}</span
										>
										{#if h.close.typed_by != null}
											<span class="block text-xs font-medium" data-close-typed
												>{closeTypedText(h.close.typed_by)}</span
											>
										{/if}
									{:else}
										<span class="font-medium">{t('portfolio-no-close')}</span>
									{/if}
								</td>
								<td class="px-1.5 py-2 text-right whitespace-nowrap" data-value>
									{h.value_chf == null ? t('study-none') : money(h.value_chf, 'CHF')}
									{#if h.quote_currency !== 'CHF' && h.value != null}
										<span class="block text-xs text-muted">{money(h.value, h.quote_currency)}</span>
									{/if}
									{#if h.rate}
										<span class={['block text-xs', h.rate.stale ? 'font-medium' : 'text-muted']} data-value-rate
											>{t('portfolio-rate-of', {
												rate: amount(h.rate.rate),
												currency: h.quote_currency,
												date: h.rate.stale
													? t('studies-price-date-stale', { date: shortDay(h.rate.session) })
													: shortDay(h.rate.session)
											})}</span
										>
									{:else if h.quote_currency !== 'CHF'}
										<span class="block text-xs font-medium">{t('portfolio-no-rate')}</span>
									{/if}
									{#if h.provisional}
										<span class="block text-xs font-medium whitespace-normal" data-provisional
											><span aria-hidden="true">⚠ </span>{t(`portfolio-provisional-${kindKey(h.provisional)}`)}</span
										>
									{/if}
									{#if h.negative_day}
										<span class="block text-xs font-medium whitespace-normal" data-negative-day
											><span aria-hidden="true">⚠ </span>{t('portfolio-negative-day', { date: shortDay(h.negative_day) })}</span
										>
									{/if}
									{#if h.not_calculated}
										<span class="block text-xs font-medium whitespace-normal" data-not-calculated
											><span aria-hidden="true">⚠ </span>{t('portfolio-not-calculated')}</span
										>
									{/if}
								</td>
								<td class="px-1.5 py-2 text-right whitespace-nowrap" data-gain>
									{gainText(h.gain_chf, h.gain_chf_kind, 'CHF')}
									{#if h.quote_currency !== 'CHF' && h.gain != null}
										<span class="block text-xs" data-gain-quote>{gainText(h.gain, h.gain_kind, h.quote_currency)}</span>
									{/if}
								</td>
								<td class="px-1.5 py-2 text-right whitespace-nowrap" data-dividends>
									{h.dividends_chf == null ? t('study-none') : money(h.dividends_chf, 'CHF')}
								</td>
								<td class="px-1.5 py-2 text-right whitespace-nowrap" data-weight>{percent(h.weight)}</td>
								<td class="px-1.5 py-2" data-zone>
									{zoneText(h)}
									{#if zonePriceText(h)}
										<span class="block text-xs text-muted" data-zone-price>{zonePriceText(h)}</span>
									{/if}
								</td>
								<td class="min-w-48 px-1.5 py-2" data-stop>
									{#if h.stop}
										{#each stopLines(h) as l (l.data)}
											<span
												class={['block', l.data === 'stop-percentage' ? '' : 'text-xs', l.strong && 'font-medium', l.data === 'stop-rule' && 'text-muted']}
												data-stop-line={l.data}
												>{#if l.data === 'stop-reached'}<span aria-hidden="true">⚠ </span>{/if}{l.text}</span
											>
										{/each}
									{:else}
										{t('study-none')}
									{/if}
									{#if found.may_record}
										<Button
											label={h.stop ? t('portfolio-stop-change') : t('portfolio-stop-set')}
											ariaLabel={h.stop
												? t('portfolio-stop-change-of', { symbol: h.symbol })
												: t('portfolio-stop-set-of', { symbol: h.symbol })}
											reason={reason_()}
											onclick={() =>
												start({ mode: 'stop', key: server.commandKey(), removeKey: server.commandKey(), holding: h })}
											class="mt-1 px-2 py-1 text-xs"
										/>
									{/if}
								</td>
							</tr>
						{/each}
					</tbody>
				</table>
			</div>
		{/if}
	</section>

	{#if found.may_record}
		<!-- No entry from a phone (E05-REQ-25). -->
		<section aria-labelledby="record-title" class="mt-8 max-sm:hidden" data-record>
			<h2 id="record-title" class="text-lg font-semibold">{t('portfolio-record-title')}</h2>
			<div class="mt-3 flex flex-wrap gap-2">
				<Button
					label={t('portfolio-new-account')}
					reason={reason_()}
					onclick={() => start({ mode: 'account', key: server.commandKey() })}
					class="px-3 py-1.5 text-sm"
				/>
				{#if found.accounts.length > 0}
					{#each SIMPLE as k (k)}
						<Button
							label={t(`portfolio-new-${k}`)}
							reason={reason_()}
							onclick={() => start({ mode: 'entry', key: server.commandKey(), kind: k })}
							class="px-3 py-1.5 text-sm"
						/>
					{/each}
					<Button
						label={t('portfolio-new-transfer')}
						reason={found.accounts.length < 2 ? t('portfolio-transfer-needs-two') : reason_()}
						onclick={() => start({ mode: 'entry', key: server.commandKey(), kind: 'transfer' })}
						class="px-3 py-1.5 text-sm"
					/>
					{#each TRADES as k (k)}
						<Button
							label={t(`portfolio-new-${k}`)}
							reason={k === 'buy' && found.securities.length === 0
								? t('portfolio-trade-needs-security')
								: k === 'sell' && found.holdings.length === 0
									? t('portfolio-sell-needs-holding')
									: reason_()}
							onclick={() => start({ mode: 'entry', key: server.commandKey(), kind: k })}
							class="px-3 py-1.5 text-sm"
						/>
					{/each}
					{#each OPENINGS as k (k)}
						<Button
							label={t(`portfolio-new-${kindKey(k)}`)}
							reason={k === 'opening_holding' && found.securities.length === 0
								? t('portfolio-trade-needs-security')
								: reason_()}
							onclick={() => start({ mode: 'entry', key: server.commandKey(), kind: k })}
							class="px-3 py-1.5 text-sm"
						/>
					{/each}
					{#each INCOMES as k (k)}
						<Button
							label={t(`portfolio-new-${kindKey(k)}`)}
							reason={k === 'dividend' && found.securities.length === 0
								? t('portfolio-trade-needs-security')
								: reason_()}
							onclick={() => start({ mode: 'entry', key: server.commandKey(), kind: k })}
							class="px-3 py-1.5 text-sm"
						/>
					{/each}
				{/if}
			</div>

			{#if open}
				<form
					onsubmit={submit}
					class="mt-4 max-w-xl space-y-4 rounded-lg border border-line bg-white px-4 py-4"
					aria-labelledby="form-title"
					data-form={open.mode}
				>
					<h3 id="form-title" class="font-semibold" tabindex="-1" {@attach focus}>{formTitle}</h3>
					{#if open.mode === 'account' || open.mode === 'rename'}
						<div class="space-y-1">
							<label for="account-name" class="block text-sm font-medium">{t('portfolio-account-name')}</label>
							<input
								id="account-name"
								bind:value={name}
								required
								maxlength="60"
								class="block w-full rounded border border-field bg-white px-3 py-2"
							/>
						</div>
						{#if open.mode === 'account'}
							<div class="space-y-1">
								<label for="account-currency" class="block text-sm font-medium">{t('portfolio-currency')}</label>
								<input
									id="account-currency"
									bind:value={currency}
									required
									maxlength="3"
									list="account-currencies"
									autocomplete="off"
									aria-describedby="account-currency-hint"
									class="block w-28 rounded border border-field bg-white px-3 py-2 font-mono uppercase"
								/>
								<datalist id="account-currencies">
									{#each COMMON_CURRENCIES as c (c)}<option value={c}></option>{/each}
								</datalist>
								<p id="account-currency-hint" class="text-sm text-muted">{t('portfolio-currency-hint')}</p>
							</div>
						{/if}
					{:else if open.mode === 'stop'}
						<p class="text-sm text-muted" data-stop-rule-form>{t('portfolio-stop-rule')}</p>
						{#if open.holding.stop}
							<p class="text-sm" data-stop-now>
								{t('portfolio-stop-now', {
									percentage: amount(open.holding.stop.percentage),
									level: open.holding.stop.level == null ? t('study-none') : money(open.holding.stop.level, open.holding.quote_currency)
								})}
							</p>
						{/if}
						<div class="space-y-1">
							<div class="flex items-center gap-1">
								<label for="stop-percentage" class="text-sm font-medium">{t('portfolio-stop-percentage')}</label>
								<Help label={t('portfolio-stop-percentage')} key="help-portfolio-stop" />
							</div>
							<input
								id="stop-percentage"
								bind:value={stopPercentage}
								required
								inputmode="decimal"
								autocomplete="off"
								aria-describedby="stop-percentage-hint"
								class="block w-28 rounded border border-field bg-white px-3 py-2"
							/>
							<p id="stop-percentage-hint" class="text-sm text-muted">{t('portfolio-stop-percentage-hint')}</p>
						</div>
						<div aria-live="polite" class="space-y-1 text-sm">
							{#if stopPreview?.level}
								<p data-stop-preview>
									{t('portfolio-stop-preview', {
										percentage: amount(stopPreview.percentage),
										level: money(stopPreview.level, open.holding.quote_currency)
									})}{#if stopPreview.highest}{' '}{t('portfolio-stop-preview-from', {
											close: money(stopPreview.highest.close, open.holding.quote_currency),
											date: shortDay(stopPreview.highest.session)
										})}{/if}
								</p>
							{/if}
							{#if stopPreview?.lowers && stopPreview.current?.level && stopPreview.level}
								<p class="font-medium" data-stop-lowers>
									{t('portfolio-stop-lowers', {
										from: money(stopPreview.current.level, open.holding.quote_currency),
										to: money(stopPreview.level, open.holding.quote_currency)
									})}
								</p>
							{/if}
						</div>
					{:else if open.mode === 'cancel'}
						<p class="text-sm">
							{t('portfolio-cancel-what', {
								kind: kindText(open.entry),
								date: shortDay(open.entry.money.date),
								amount: amountText(open.entry.money)
							})}
						</p>
					{:else if kind}
						{#if isOpening(kind)}
							<p class="text-sm text-muted" data-opening-hint>
								<span class="inline-flex items-center gap-1"
									>{t('portfolio-opening-mark')}<Help label={t('portfolio-opening-mark')} key="help-portfolio-opening" /></span
								>
								{t('portfolio-opening-hint')}
							</p>
						{/if}
						<div class="space-y-1">
							<label for="entry-date" class="block text-sm font-medium">{t('portfolio-date')}</label>
							<input
								id="entry-date"
								type="date"
								bind:value={date}
								max={found.today}
								required
								class="block rounded border border-field bg-white px-3 py-2"
							/>
						</div>
						{#if kind === 'transfer'}
							<div class="space-y-1">
								<label for="entry-from" class="block text-sm font-medium">{t('portfolio-from-account')}</label>
								<select id="entry-from" bind:value={account} class="block rounded border border-field bg-white px-3 py-2">
									{#each found.accounts as a (a.id)}<option value={a.id}>{a.name} ({a.currency})</option>{/each}
								</select>
							</div>
							<div class="space-y-1">
								<label for="entry-to" class="block text-sm font-medium">{t('portfolio-to-account')}</label>
								<select id="entry-to" bind:value={toAccount} class="block rounded border border-field bg-white px-3 py-2">
									{#each found.accounts as a (a.id)}<option value={a.id}>{a.name} ({a.currency})</option>{/each}
								</select>
							</div>
						{:else if found.accounts.length > 1 || open.mode === 'correct'}
							<div class="space-y-1">
								<label for="entry-account" class="block text-sm font-medium">{t('portfolio-bank-account')}</label>
								<select id="entry-account" bind:value={account} class="block rounded border border-field bg-white px-3 py-2">
									{#each found.accounts as a (a.id)}<option value={a.id}>{a.name} ({a.currency})</option>{/each}
								</select>
							</div>
						{:else}
							<p class="text-sm" data-only-account>
								{t('portfolio-only-account', { name: found.accounts[0]?.name ?? '' })}
							</p>
						{/if}
						{#if namesSecurity(kind)}
							<datalist id="trade-securities">
								{#each found.securities as sec (sec.symbol)}<option value={sec.symbol}>{sec.company ?? ''}</option>{/each}
							</datalist>
							<div class="space-y-1">
								<label for="trade-security" class="block text-sm font-medium">{t('portfolio-security')}</label>
								<input
									id="trade-security"
									bind:value={security}
									required
									list="trade-securities"
									autocomplete="off"
									aria-describedby="trade-security-hint"
									class="block w-48 rounded border border-field bg-white px-3 py-2 font-mono uppercase"
								/>
								<p id="trade-security-hint" class="text-sm text-muted" data-security-of>
									{preview?.quote_currency
										? t('portfolio-security-of', {
												company: preview.company ?? security.toUpperCase(),
												currency: preview.quote_currency
											})
										: t('portfolio-security-hint')}
								</p>
								{#if preview?.currency_held}
									<p class="text-sm text-error" data-currency-held>
										{t('portfolio-currency-held', { currency: preview.currency_held })}
									</p>
								{/if}
								{#each preview?.open_splits ?? [] as split (split.id)}
									<p class="text-sm" data-split-new-shares>
										{t('portfolio-trade-split-waiting', splitNames(split))}
									</p>
								{/each}
							</div>
							<div class="space-y-1">
								<label for="trade-quantity" class="block text-sm font-medium">{t('portfolio-quantity')}</label>
								<input
									id="trade-quantity"
									bind:value={quantity}
									required
									inputmode="decimal"
									autocomplete="off"
									class="block w-48 rounded border border-field bg-white px-3 py-2 text-right"
								/>
							</div>
							{#if kind === 'opening_holding'}
							<div class="space-y-1">
								<label for="opening-cost" class="block text-sm font-medium"
									>{quoteCurrency
										? t('portfolio-opening-cost', { currency: quoteCurrency })
										: t('portfolio-opening-cost-quote')}</label
								>
								<input
									id="opening-cost"
									bind:value={cost}
									required
									inputmode="decimal"
									autocomplete="off"
									aria-describedby="opening-cost-hint"
									class="block w-48 rounded border border-field bg-white px-3 py-2 text-right"
								/>
								<p id="opening-cost-hint" class="text-sm text-muted">{t('portfolio-opening-cost-hint')}</p>
							</div>
							{#if !oneCost}
								<div class="space-y-1">
									<label for="opening-cost-chf" class="block text-sm font-medium">{t('portfolio-opening-cost-chf')}</label>
									<input
										id="opening-cost-chf"
										bind:value={costChf}
										required
										inputmode="decimal"
										autocomplete="off"
										aria-describedby="opening-cost-chf-hint"
										class="block w-48 rounded border border-field bg-white px-3 py-2 text-right"
									/>
									<p id="opening-cost-chf-hint" class="text-sm text-muted">{t('portfolio-opening-cost-chf-hint')}</p>
								</div>
							{/if}
							{:else}
							<div class="space-y-1">
								<label for="trade-price" class="block text-sm font-medium"
									>{t('portfolio-price', { currency: preview?.quote_currency ?? '' })}</label
								>
								<input
									id="trade-price"
									bind:value={price}
									required
									inputmode="decimal"
									autocomplete="off"
									aria-describedby="trade-price-hint"
									class="block w-48 rounded border border-field bg-white px-3 py-2 text-right"
								/>
								<p id="trade-price-hint" class="text-sm text-muted">{t('portfolio-price-hint')}</p>
							</div>
							<div class="space-y-1">
								<label for="trade-fees" class="block text-sm font-medium"
									>{t('portfolio-fees', { currency: accountOf(account)?.currency ?? '' })}</label
								>
								<input
									id="trade-fees"
									bind:value={fees}
									inputmode="decimal"
									autocomplete="off"
									class="block w-48 rounded border border-field bg-white px-3 py-2 text-right"
								/>
							</div>
							<div class="space-y-1">
								<div class="flex items-center gap-1">
									<label for="trade-settled" class="text-sm font-medium"
										>{t('portfolio-settled', { currency: accountOf(account)?.currency ?? '' })}</label
									>
									<Help
										label={t('portfolio-settled', { currency: accountOf(account)?.currency ?? '' })}
										key="help-portfolio-settled"
									/>
								</div>
								<input
									id="trade-settled"
									bind:value={sum}
									oninput={() => (settledTouched = true)}
									required
									inputmode="decimal"
									autocomplete="off"
									aria-describedby="trade-settled-hint"
									class="block w-48 rounded border border-field bg-white px-3 py-2 text-right"
								/>
								<p id="trade-settled-hint" class="text-sm text-muted">{t('portfolio-settled-hint')}</p>
								{#if preview?.proposed_amount}
									<p class="text-sm" data-proposed>
										{t('portfolio-proposed', {
											amount: money(preview.proposed_amount, accountOf(account)?.currency ?? '')
										})}
									</p>
								{/if}
								{#if preview?.implied_rate && preview.quote_currency}
									<p class="text-sm font-medium" data-implied-rate>
										{t('portfolio-implied-rate', {
											rate: amount(preview.implied_rate),
											account: accountOf(account)?.currency ?? '',
											quote: preview.quote_currency
										})}
									</p>
								{/if}
							</div>
							{#if preview?.rate}
								<p class="text-sm" data-rate-kept>
									{t('portfolio-rate-kept', {
										rate: amount(preview.rate.rate),
										currency: accountOf(account)?.currency ?? '',
										date: shortDay(preview.rate.session)
									})}
								</p>
							{:else if preview?.rate_needed}
								<div class="space-y-1">
									<div class="flex items-center gap-1">
										<label for="trade-rate" class="text-sm font-medium"
											>{t('portfolio-rate-typed', {
												currency: accountOf(account)?.currency ?? '',
												date: shortDay(date)
											})}</label
										>
										<Help label={t('glossary-typed-rate')} key="help-portfolio-rate" />
									</div>
									<input
										id="trade-rate"
										bind:value={rateTyped}
										required
										inputmode="decimal"
										autocomplete="off"
										aria-describedby="trade-rate-hint"
										class="block w-48 rounded border border-field bg-white px-3 py-2 text-right"
									/>
									<p id="trade-rate-hint" class="text-sm text-muted">{t('portfolio-rate-typed-hint')}</p>
								</div>
							{/if}
							{/if}
						{:else if kind === 'dividend'}
							<!-- E05-REQ-56 to 59 — from the bank's statement: no rate of withholding is
							     guessed, the country of the exchange is proposed and changeable. -->
							<datalist id="dividend-securities">
								{#each found.securities as sec (sec.symbol)}<option value={sec.symbol}>{sec.company ?? ''}</option>{/each}
							</datalist>
							<div class="space-y-1">
								<label for="dividend-security" class="block text-sm font-medium">{t('portfolio-security')}</label>
								<input
									id="dividend-security"
									bind:value={security}
									required
									list="dividend-securities"
									autocomplete="off"
									aria-describedby="dividend-security-hint"
									class="block w-48 rounded border border-field bg-white px-3 py-2 font-mono uppercase"
								/>
								<p id="dividend-security-hint" class="text-sm text-muted" data-security-of>
									{preview?.quote_currency
										? t('portfolio-security-of', {
												company: preview.company ?? security.toUpperCase(),
												currency: preview.quote_currency
											})
										: t('portfolio-dividend-security-hint')}
								</p>
							</div>
							<div class="space-y-1">
								<label for="dividend-currency" class="block text-sm font-medium">{t('portfolio-dividend-currency')}</label>
								<input
									id="dividend-currency"
									bind:value={incomeCurrency}
									oninput={() => (incomeCurrencyTouched = true)}
									required
									maxlength="3"
									autocomplete="off"
									aria-describedby="dividend-currency-hint"
									class="block w-28 rounded border border-field bg-white px-3 py-2 font-mono uppercase"
								/>
								<p id="dividend-currency-hint" class="text-sm text-muted">{t('portfolio-dividend-currency-hint')}</p>
							</div>
							<div class="space-y-1">
								<label for="dividend-gross" class="block text-sm font-medium"
									>{t('portfolio-gross', { currency: incomeCurrency.toUpperCase() })}</label
								>
								<input
									id="dividend-gross"
									bind:value={gross}
									required
									inputmode="decimal"
									autocomplete="off"
									class="block w-48 rounded border border-field bg-white px-3 py-2 text-right"
								/>
							</div>
							<div class="space-y-1">
								<div class="flex items-center gap-1">
									<label for="dividend-withheld" class="text-sm font-medium"
										>{t('portfolio-withheld', { currency: incomeCurrency.toUpperCase() })}</label
									>
									<Help label={t('glossary-withholding-tax')} key="help-portfolio-withheld" />
								</div>
								<input
									id="dividend-withheld"
									bind:value={withheld}
									required
									inputmode="decimal"
									autocomplete="off"
									aria-describedby="dividend-withheld-hint"
									class="block w-48 rounded border border-field bg-white px-3 py-2 text-right"
								/>
								<p id="dividend-withheld-hint" class="text-sm text-muted">{t('portfolio-withheld-hint')}</p>
							</div>
							<div class="space-y-1">
								<label for="dividend-country" class="block text-sm font-medium">{t('portfolio-withholding-country')}</label>
								<input
									id="dividend-country"
									bind:value={country}
									oninput={() => (countryTouched = true)}
									required
									maxlength="2"
									autocomplete="off"
									aria-describedby="dividend-country-hint"
									class="block w-20 rounded border border-field bg-white px-3 py-2 font-mono uppercase"
								/>
								<p id="dividend-country-hint" class="text-sm text-muted">{t('portfolio-country-hint')}</p>
							</div>
							<div class="space-y-1">
								<label for="dividend-ex-date" class="block text-sm font-medium">{t('portfolio-ex-date')}</label>
								<input
									id="dividend-ex-date"
									type="date"
									bind:value={exDate}
									max={date || found.today}
									class="block rounded border border-field bg-white px-3 py-2"
								/>
							</div>
							<div class="space-y-1">
								<label for="dividend-settled" class="block text-sm font-medium"
									>{t('portfolio-settled', { currency: accountOf(account)?.currency ?? '' })}</label
								>
								<input
									id="dividend-settled"
									bind:value={sum}
									oninput={() => (settledTouched = true)}
									required
									inputmode="decimal"
									autocomplete="off"
									aria-describedby="dividend-settled-hint"
									class="block w-48 rounded border border-field bg-white px-3 py-2 text-right"
								/>
								<p id="dividend-settled-hint" class="text-sm text-muted">{t('portfolio-dividend-settled-hint')}</p>
								{#if preview?.proposed_amount}
									<p class="text-sm" data-proposed>
										{t('portfolio-dividend-proposed', {
											amount: money(preview.proposed_amount, accountOf(account)?.currency ?? '')
										})}
									</p>
								{/if}
							</div>
							{#if preview?.rate}
								<p class="text-sm" data-rate-kept>
									{t('portfolio-rate-kept', {
										rate: amount(preview.rate.rate),
										currency: accountOf(account)?.currency ?? '',
										date: shortDay(preview.rate.session)
									})}
								</p>
							{:else if preview?.rate_needed}
								<div class="space-y-1">
									<div class="flex items-center gap-1">
										<label for="dividend-rate" class="text-sm font-medium"
											>{t('portfolio-rate-typed', {
												currency: accountOf(account)?.currency ?? '',
												date: shortDay(date)
											})}</label
										>
										<Help label={t('glossary-typed-rate')} key="help-portfolio-rate" />
									</div>
									<input
										id="dividend-rate"
										bind:value={rateTyped}
										required
										inputmode="decimal"
										autocomplete="off"
										aria-describedby="dividend-rate-hint"
										class="block w-48 rounded border border-field bg-white px-3 py-2 text-right"
									/>
									<p id="dividend-rate-hint" class="text-sm text-muted">{t('portfolio-rate-typed-hint')}</p>
								</div>
							{/if}
						{:else if kind === 'fee' || kind === 'other_income'}
							<!-- E05-REQ-64 to 66 — an amount and what it is for; other income may be a
							     withholding refund, with its country and, optionally, its dividend. -->
							<div class="space-y-1">
								<label for="income-amount" class="block text-sm font-medium"
									>{t('portfolio-amount', { currency: accountOf(account)?.currency ?? '' })}</label
								>
								<input
									id="income-amount"
									bind:value={sum}
									required
									inputmode="decimal"
									autocomplete="off"
									class="block w-48 rounded border border-field bg-white px-3 py-2 text-right"
								/>
							</div>
							<div class="space-y-1">
								<label for="income-description" class="block text-sm font-medium">{t('portfolio-description')}</label>
								<input
									id="income-description"
									bind:value={description}
									required
									maxlength="200"
									autocomplete="off"
									aria-describedby="income-description-hint"
									class="block w-full rounded border border-field bg-white px-3 py-2"
								/>
								<p id="income-description-hint" class="text-sm text-muted">
									{t(kind === 'fee' ? 'portfolio-fee-hint' : 'portfolio-other-income-hint')}
								</p>
							</div>
							{#if kind === 'other_income'}
								<div class="flex items-center gap-2">
									<input id="income-refund" type="checkbox" bind:checked={refund} class="size-4" />
									<label for="income-refund" class="text-sm font-medium">{t('portfolio-refund')}</label>
									<Help label={t('portfolio-refund-help-label')} key="help-portfolio-refund" />
								</div>
								{#if refund}
									<div class="space-y-1">
										<label for="refund-country" class="block text-sm font-medium">{t('portfolio-refund-country')}</label>
										<input
											id="refund-country"
											bind:value={country}
											required
											maxlength="2"
											autocomplete="off"
											aria-describedby="refund-country-hint"
											class="block w-20 rounded border border-field bg-white px-3 py-2 font-mono uppercase"
										/>
										<p id="refund-country-hint" class="text-sm text-muted">{t('portfolio-country-hint')}</p>
									</div>
									<div class="space-y-1">
										<label for="refund-dividend" class="block text-sm font-medium">{t('portfolio-refund-dividend')}</label>
										<select id="refund-dividend" bind:value={refunds} class="block rounded border border-field bg-white px-3 py-2">
											<option value="">{t('portfolio-refund-no-dividend')}</option>
											{#each dividendsForRefund as d (d.id)}
												<option value={d.id}>{dividendChoice(d)}</option>
											{/each}
										</select>
									</div>
								{/if}
							{/if}
						{:else}
							<div class="space-y-1">
								<label for="entry-amount" class="block text-sm font-medium">
									{kind === 'transfer'
										? t('portfolio-amount-leaving', { currency: accountOf(account)?.currency ?? '' })
										: t('portfolio-amount', { currency: accountOf(account)?.currency ?? '' })}
								</label>
								<input
									id="entry-amount"
									bind:value={sum}
									required
									inputmode="decimal"
									autocomplete="off"
									class="block w-48 rounded border border-field bg-white px-3 py-2 text-right"
								/>
							</div>
							{#if kind === 'transfer' && !oneCurrency}
								<div class="space-y-1">
									<label for="entry-to-amount" class="block text-sm font-medium">
										{t('portfolio-amount-arriving', { currency: accountOf(toAccount)?.currency ?? '' })}
									</label>
									<input
										id="entry-to-amount"
										bind:value={toSum}
										required
										inputmode="decimal"
										autocomplete="off"
										class="block w-48 rounded border border-field bg-white px-3 py-2 text-right"
									/>
								</div>
							{/if}
							{#if kind !== 'transfer'}
								{#if kind === 'opening_cash'}
									<p class="text-sm text-muted" data-opening-contributor>{t('portfolio-opening-cash-contributor')}</p>
								{/if}
								{#if found.only_member && open.mode !== 'correct'}
									<p class="text-sm" data-only-member>
										{t(kind === 'withdrawal' ? 'portfolio-paid-to' : 'portfolio-paid-by', {
											name: found.members.find((m) => m.id === found?.only_member)?.name ?? ''
										})}
									</p>
								{:else}
									<div class="space-y-1">
										<label for="entry-member" class="block text-sm font-medium">
											{t(kind === 'withdrawal' ? 'portfolio-payee' : 'portfolio-contributor')}
										</label>
										<select id="entry-member" bind:value={member} required class="block rounded border border-field bg-white px-3 py-2">
											<option value="" disabled>{t('portfolio-choose-member')}</option>
											{#each found.members as m (m.id)}
												<option value={m.id}>{m.closed ? t('portfolio-member-closed', { name: m.name }) : m.name}</option>
											{/each}
										</select>
									</div>
								{/if}
							{/if}
						{/if}
					{/if}
					{#if open.mode === 'correct' || open.mode === 'cancel'}
						<div class="space-y-1">
							<div class="flex items-center gap-1">
								<label for="entry-reason" class="text-sm font-medium">{t('portfolio-reason')}</label>
								<Help label={t('portfolio-reason')} key="help-portfolio-reversal" />
							</div>
							<textarea
								id="entry-reason"
								bind:value={reason}
								required
								maxlength="500"
								rows="2"
								class="block w-full rounded border border-field bg-white px-3 py-2"
							></textarea>
						</div>
					{/if}
					<div class="flex flex-wrap items-center gap-x-3 gap-y-1">
						<Button
							type="submit"
							filled
							label={open.mode === 'cancel'
								? t('portfolio-cancel-send')
								: open.mode === 'correct'
									? t('portfolio-correct-send')
									: t('portfolio-save')}
							working={sending}
							workingLabel={t('button-working')}
							class="px-4 py-2 font-medium"
						/>
						{#if open.mode === 'stop' && open.holding.stop}
							<Button
								label={t('portfolio-stop-remove')}
								reason={reason_()}
								onclick={removeOpenStop}
								class="px-4 py-2"
							/>
						{/if}
						<Button label={t('portfolio-close')} reason={reason_()} onclick={close} class="px-4 py-2" />
					</div>
					<div role="alert">
						{#if formRefusal}
							<p class="rounded bg-error-soft px-3 py-2 text-sm wrap-anywhere text-error" data-refusal>
								{formRefusal.text()}
							</p>
						{/if}
					</div>
				</form>
			{/if}
		</section>
	{/if}

	<section aria-labelledby="entries-title" class="mt-8">
		<h2 id="entries-title" class="text-lg font-semibold">{t('portfolio-entries-title')}</h2>
		<p class="mt-1 text-sm text-muted">{t('portfolio-zone', { zone })}</p>
		{#if found.entries.length === 0}
			<p class="mt-2" data-no-entry>{t('portfolio-no-entry')}</p>
		{:else}
			<ul class="mt-3 space-y-3 sm:hidden" aria-label={t('portfolio-entries-title')}>
				{#each found.entries as e (e.id)}
					<li class="rounded-lg border border-line bg-white px-4 py-3 text-sm" data-entry-card={e.number}>
						<p class="font-medium">
							{t('portfolio-number', { number: e.number })} · {kindText(e)}
							{#if isOpening(e.kind)}<span class="text-muted" data-opening>({t('portfolio-opening-mark')})</span>{/if}
						</p>
						<p>{shortDay(e.money.date)} · {accountText(e.money)}</p>
						<p>{entryAmountText(e)}</p>
						{#each tradeText(e.money) as l, i (i)}<p class="text-muted">{l}</p>{/each}
						{#if e.money.member}<p>{memberText(e.money)}</p>{/if}
						<p class="text-muted">{t('portfolio-recorded-by', { name: e.author, date: shortMoment(e.recorded_at) })}</p>
						{#if e.reason}<p class="whitespace-pre-wrap wrap-anywhere">{t('portfolio-reason-is', { reason: e.reason })}</p>{/if}
						{#each links(e) as l, i (i)}<p>{l}</p>{/each}
					</li>
				{/each}
			</ul>
			<div class="mt-3 overflow-x-auto max-sm:hidden">
				<table class="w-full rounded-lg border border-line bg-white text-left text-sm">
					<thead class="border-b border-line">
						<tr>
							<th scope="col" class="px-3 py-2">{t('portfolio-col-number')}</th>
							<th scope="col" class="px-3 py-2">{t('portfolio-col-kind')}</th>
							<th scope="col" class="px-3 py-2">{t('portfolio-date')}</th>
							<th scope="col" class="px-3 py-2">{t('portfolio-bank-account')}</th>
							<th scope="col" class="px-3 py-2 text-right">{t('portfolio-col-amount')}</th>
							<th scope="col" class="px-3 py-2">{t('portfolio-col-member')}</th>
							<th scope="col" class="px-3 py-2">{t('portfolio-col-recorded')}</th>
							<th scope="col" class="px-3 py-2">
								<span class="inline-flex items-center gap-1"
									>{t('portfolio-col-reason')}<Help label={t('portfolio-col-reason')} key="help-portfolio-reversal" /></span
								>
							</th>
							{#if found.may_record}
								<th scope="col" class="px-3 py-2"><span class="sr-only">{t('portfolio-col-actions')}</span></th>
							{/if}
						</tr>
					</thead>
					<tbody>
						{#each found.entries as e (e.id)}
							<tr class="border-b border-line align-top last:border-0" data-entry={e.number}>
								<th scope="row" class="px-3 py-2 font-normal">{e.number}</th>
								<td class="px-3 py-2" data-kind>
									{kindText(e)}
									{#if isOpening(e.kind)}
										<span class="mt-1 block w-fit rounded border border-line px-1 text-xs" data-opening
											>{t('portfolio-opening-mark')}</span
										>
									{/if}
								</td>
								<td class="px-3 py-2 whitespace-nowrap">{shortDay(e.money.date)}</td>
								<td class="px-3 py-2 wrap-anywhere">{accountText(e.money)}</td>
								<td class="px-3 py-2 text-right whitespace-nowrap" data-amount
									>{entryAmountText(e)}{#each tradeText(e.money) as l, i (i)}<span
											class="block text-xs whitespace-normal text-muted"
											data-trade>{l}</span
										>{/each}</td
								>
								<td class="px-3 py-2 wrap-anywhere">{memberText(e.money)}</td>
								<td class="px-3 py-2" data-recorded>
									{t('portfolio-recorded-by', { name: e.author, date: shortMoment(e.recorded_at) })}
								</td>
								<td class="px-3 py-2 wrap-anywhere" data-links>
									{#if e.reason}<p class="whitespace-pre-wrap" data-reason>{e.reason}</p>{/if}
									{#each links(e) as l, i (i)}<p class="text-muted">{l}</p>{/each}
								</td>
								{#if found.may_record}
									<td class="px-3 py-2 whitespace-nowrap">
										{#if changeable(e)}
											<Button
												label={t('portfolio-correct')}
												ariaLabel={t('portfolio-correct-of', { number: e.number })}
												reason={reason_()}
												onclick={() => start({ mode: 'correct', key: server.commandKey(), entry: e })}
												class="px-2 py-1 text-sm"
											/>
											<Button
												label={t('portfolio-cancel')}
												ariaLabel={t('portfolio-cancel-of', { number: e.number })}
												reason={reason_()}
												onclick={() => start({ mode: 'cancel', key: server.commandKey(), entry: e })}
												class="px-2 py-1 text-sm"
											/>
										{/if}
									</td>
								{/if}
							</tr>
						{/each}
					</tbody>
				</table>
			</div>
		{/if}
		{#if found.split_rescales.length > 0}
			<!-- E05-REQ-79 — what each confirmed split did to the holdings, with who and when. -->
			<h3 class="mt-6 font-semibold" id="split-rescales-title">{t('portfolio-split-rescales-title')}</h3>
			<ul class="mt-2 space-y-1 text-sm" aria-labelledby="split-rescales-title">
				{#each found.split_rescales as r, i (i)}
					<li data-split-rescale>
						{t('portfolio-split-rescale', {
							symbol: r.symbol,
							ratio: `${amount(r.new_shares)}:${amount(r.old_shares)}`,
							date: shortDay(r.date),
							account: r.account.name,
							before: amount(r.quantity_before),
							after: amount(r.quantity_after),
							averageBefore: amount(r.average_before),
							averageAfter: amount(r.average_after),
							currency: r.quote_currency,
							cost: amount(r.cost_chf),
							name: r.by,
							at: shortMoment(r.at)
						})}
					</li>
				{/each}
			</ul>
		{/if}
	</section>
{/if}
