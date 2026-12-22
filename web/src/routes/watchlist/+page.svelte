<!-- E03-REQ-05, 07, 11 to 14 — fetch a company, follow it, and the securities followed.
     E04-REQ-102, 103, 106 — update one security, or the selection of an administrator.
     E04-REQ-117, 118 — the run of a selection or of all that this page started, followed to its end.
     E04-REQ-42, 49, 51 — a stale price, a failed last update and a ticker not found, in text.
     E03-REQ-200 to 204 — « Créer l'étude » on a row without a study, from its stored facts. -->
<script lang="ts">
	import { goto } from '$app/navigation';
	import { onMount } from 'svelte';
	import Button from '#lib/Button.svelte';
	import * as server from '#lib/commands.ts';
	import Field from '#lib/Field.svelte';
	import { followRuns, watchlistOutcome, watchRuns } from '#lib/follow.ts';
	import Form from '#lib/Form.svelte';
	import WaitingSplits from '#lib/WaitingSplits.svelte';
	import { session } from '#lib/session.svelte.ts';
	import { amount, shortDay, shortMoment, t } from '#lib/text.svelte.ts';
	import { positionText, updateFailedText } from '#lib/verdict.ts';

	let securities = $state<server.WatchedSecurity[] | null>(null);
	/** The saved time zone that the server does not know: the age of a price counts in
	 * Europe/Zurich, and the page says so. */
	let unknownZone = $state<string | null>(null);
	let refusal = $state<server.Refusal | null>(null);
	let done = $state<string | null>(null);
	let ticker = $state('');
	let found = $state<(server.Company & { symbol: string }) | null>(null);

	const changes = $derived(session.installation?.member?.access_level !== 'read_only');
	// Only an administrator ticks securities to update them together (E04-REQ-102, 108).
	const selects = $derived(session.installation?.member?.access_level === 'administrator');
	let selected = $state<string[]>([]);
	/**
	 * A symbol, `selection` or `all`, while its update goes: one at a time. The other update buttons
	 * are then inactive, with the reason beside them; the one chosen says that it works
	 * (E04-REQ-111, 113).
	 */
	let updating = $state<string | null>(null);
	/** Why an update asked here was refused, under its button: a symbol, or `run` for a selection
	 * or all (E04-REQ-115). */
	let updateRefusal = $state<{ at: string; refusal: server.Refusal } | null>(null);
	/** How the run of a selection or of all that this page started ended (E04-REQ-117). */
	let outcome = $state('');
	/** The run that this page started is no longer in the log: the "Data provider" page says how
	 * it ended. */
	let ended = $state(false);
	/**
	 * A run goes that this page did not start: the schedule's, or another administrator's. Read
	 * from the runs when the page opens, and while it follows a run, as the "Data provider" page
	 * does; the administrators alone read the runs (E04-REQ-111).
	 */
	let elsewhere = $state(false);
	let open = true;
	const button = 'button px-3 py-1 text-sm';
	/** Why the button of `what` does not act while an update goes: another one is going. */
	const goingReason = (what: string) =>
		(updating !== null && updating !== what) || (updating === null && elsewhere)
			? t('button-reason-updating')
			: null;
	const lineReason = (symbol: string) => goingReason(symbol);
	const refusedAt = (at: string) => (updateRefusal?.at === at ? updateRefusal.refusal : null);
	/** The symbol whose study is being created: one at a time. */
	let creating = $state<string | null>(null);
	/**
	 * Why « Créer l'étude » cannot act on a row: EODHD does not know its symbol (E03-REQ-201), or
	 * no fetch described it yet, as for a candidate accepted before the night's run (E03-REQ-202);
	 * else while another creation waits for its answer.
	 */
	const createReason = (line: server.WatchedSecurity) =>
		line.not_found_since
			? t('watchlist-create-study-not-found', { date: shortDay(line.not_found_since) })
			: line.company === null
				? t('watchlist-create-study-no-data')
				: creating !== null && creating !== line.symbol
					? t('button-reason-wait')
					: null;

	async function read() {
		const read = await server.readWatchlist();
		securities = read.securities;
		unknownZone = read.unknown_zone;
	}

	/** The date of a price, marked in text when it is stale (E04-REQ-51). */
	const dateText = (line: server.WatchedSecurity, date: string) =>
		line.stale ? t('watchlist-date-stale', { date: shortDay(date) }) : shortDay(date);

	/** A failure keeps the ticker in its field (E03-REQ-07). */
	async function lookUp() {
		done = null;
		found = null;
		found = await server.lookUp(ticker);
	}

	async function follow() {
		if (!found) return;
		await server.follow(found.symbol);
		done = t('watchlist-followed', { symbol: found.symbol });
		found = null;
		ticker = '';
		await read();
	}

	async function stopFollowing(symbol: string) {
		done = null;
		refusal = await session.attempt(async () => {
			await server.stopFollowing(symbol);
			done = t('watchlist-removed', { symbol });
		});
		refusal ??= await session.attempt(read);
	}

	function toggle(symbol: string, ticked: boolean) {
		selected = ticked ? [...selected, symbol] : selected.filter((s) => s !== symbol);
	}

	/**
	 * "Update" on a line: the run of that security, awaited up to 25 seconds (E04-REQ-103, 106).
	 * The list is read again on every outcome, a failure too: the run may have found a split.
	 */
	async function updateOne(symbol: string) {
		if (updating) return;
		updating = symbol;
		done = null;
		outcome = '';
		updateRefusal = null;
		const refused = await session.attempt(async () => {
			const outcome = await server.updateOne(symbol);
			await read();
			if (outcome.state === 'failed') throw new server.UpdateFailed(symbol, outcome);
			done = t(outcome.state === 'done' ? 'one-done' : 'one-going', { symbol });
		});
		if (refused) updateRefusal = { at: symbol, refusal: refused };
		updating = null;
	}

	/**
	 * « Créer l'étude » on a row: the study from the stored facts of its security, which asks
	 * EODHD nothing, then its page; a study that another member created meanwhile opens, and its
	 * page says that it existed (E03-REQ-200, 204). A refusal is said under the row.
	 */
	async function createStudy(symbol: string) {
		if (creating) return;
		creating = symbol;
		done = null;
		updateRefusal = null;
		const refused = await session.attempt(async () => {
			const { id, existed } = await server.createStudy({ ticker: symbol });
			await goto(`/studies/${id}`, { state: existed ? { existed } : {} });
		});
		creating = null;
		if (refused) {
			updateRefusal = { at: symbol, refusal: refused };
			// The row may have changed meanwhile: removed, described, or studied (review).
			await session.attempt(read);
		}
	}

	/** Only the lines still listed: a security removed meanwhile is not sent. */
	const tickedLines = () => selected.filter((s) => securities?.some((line) => line.symbol === s));

	/**
	 * "Update the selection" or "Update all securities": the run starts, and the page follows it
	 * to its end with the loop of the "Data provider" page, says how it ended, and reads its lines
	 * again (E04-REQ-117, 118).
	 */
	async function updateRun(what: 'selection' | 'all') {
		if (updating || elsewhere || (what === 'selection' && tickedLines().length === 0)) return;
		updating = what;
		done = null;
		outcome = '';
		ended = false;
		updateRefusal = null;
		const refused = await session.attempt(async () => {
			const tickers = tickedLines();
			const { id } =
				what === 'selection' ? await server.updateSelection(tickers) : await server.startRun();
			if (what === 'selection') selected = [];
			const run = await followRun(id);
			if (!open) return;
			if (run) outcome = watchlistOutcome(run);
			else ended = true;
			await read();
		});
		if (refused) updateRefusal = { at: 'run', refusal: refused };
		updating = null;
	}

	/** The run of this identifier, once no run goes; `null` when the log does not hold it. Failed
	 * reads say why under the buttons, and the page keeps asking, less often. */
	async function followRun(started: string): Promise<server.Run | null> {
		let state: server.RunState | null = null;
		await followRuns({
			open: () => open,
			underWay: () => state === null || state.running,
			take: async () => {
				state = await server.readRuns();
				// A run that another page or the schedule started meanwhile: the buttons wait for
				// it once this one ends, and the watch below follows it.
				elsewhere = state.runs.some((r) => r.id !== started && going(r));
				if (updateRefusal?.at === 'run') updateRefusal = null;
			},
			refused: (refusal) => (updateRefusal = { at: 'run', refusal })
		});
		return (state as server.RunState | null)?.runs.find((r) => r.id === started) ?? null;
	}

	/** Still going: not ended, and not cut with its server. */
	const going = (run: server.Run) => run.ended_at === null && run.stop === null;

	/**
	 * Runs that this page did not start, watched for as long as the page is open: the buttons
	 * wait for them. The watch goes on while this page updates, so that a run started elsewhere
	 * meanwhile or afterwards keeps the buttons waiting (review of story 4.10). A failed read
	 * leaves them as they are: the server refuses an update while a run goes.
	 */
	function watchElsewhere() {
		void watchRuns({
			open: () => open,
			underWay: () => elsewhere,
			take: async () => {
				const state = await server.readRuns();
				if (updating === null) elsewhere = state.running;
			}
		});
	}

	onMount(() => {
		void (async () => {
			refusal = await session.attempt(read);
		})();
		if (selects) watchElsewhere();
		return () => (open = false);
	});
</script>

<svelte:head><title>{t('watchlist-title')} · {t('app-name')}</title></svelte:head>

<h1 class="text-2xl font-semibold">{t('watchlist-title')}</h1>
<div role="alert">
	{#if refusal}
		<p class="mt-4 rounded bg-error-soft px-3 py-2 text-sm text-error">{refusal.text()}</p>
	{/if}
</div>
<div role="status">
	{#if updating && updating !== 'selection' && updating !== 'all'}
		<!-- No `aria-busy`: it may keep the status from being announced. -->
		<p class="mt-4 text-sm">{t('one-updating', { symbol: updating })}</p>
	{:else if done}<p class="mt-4 text-sm">{done}</p>{/if}
</div>

{#if changes}
	<!-- A phone reads the watchlist; a company is fetched on a wider screen (UX review, item 4). -->
	<section class="mt-4 max-w-md space-y-4 max-sm:hidden">
		<Form action={t('watchlist-look-up')} send={lookUp}>
			<Field
				label={t('watchlist-ticker')}
				hint={t('watchlist-ticker-hint')}
				bind:value={ticker}
				autocomplete="off"
				autocapitalize="characters"
				spellcheck="false"
			/>
		</Form>
		{#if found}
			<div class="space-y-3 rounded-lg border border-line bg-white px-4 py-3">
				<h2 class="font-semibold">{found.name ?? found.symbol}</h2>
				<dl class="grid grid-cols-[auto_1fr] gap-x-4 gap-y-1 text-sm">
					<dt class="text-muted">{t('watchlist-symbol')}</dt>
					<dd>{found.symbol}</dd>
					<dt class="text-muted">{t('watchlist-exchange')}</dt>
					<dd>{found.exchange ?? t('watchlist-unknown')}</dd>
					<dt class="text-muted">{t('watchlist-quote-currency')}</dt>
					<dd>{found.quote_currency}</dd>
					<dt class="text-muted">{t('watchlist-statement-currency')}</dt>
					<dd>{found.statement_currency ?? t('watchlist-unknown')}</dd>
				</dl>
				<Form action={t('watchlist-follow')} send={follow} />
			</div>
		{/if}
	</section>
{/if}

{#if unknownZone}
	<p class="mt-4 max-w-prose text-sm">{t('days-zone-unknown', { zone: unknownZone })}</p>
{/if}

<!-- Why the last update of a line failed, or since when EODHD does not know its ticker. -->
{#snippet lastUpdate(line: server.WatchedSecurity)}
	{#if line.not_found_since}
		<p class="text-sm" data-not-found>
			{t('update-not-found', { date: shortDay(line.not_found_since) })}
		</p>
	{:else if line.last_update}
		<p class="text-sm" data-update-failed>{updateFailedText(line.last_update)}</p>
	{/if}
{/snippet}

<!-- Why the update of a line was refused, under it (E04-REQ-115). -->
{#snippet lineRefusal(symbol: string)}
	<div role="alert">
		{#if refusedAt(symbol)}
			<p class="mt-2 rounded bg-error-soft px-3 py-2 text-sm text-error" data-refusal>
				{refusedAt(symbol)?.text()}
			</p>
		{/if}
	</div>
{/snippet}

<!-- E04-REQ-68 — the study of the line has new data waiting: a mark in words beside its zone. -->
{#snippet waiting(line: server.WatchedSecurity)}
	{#if line.new_data}
		<span class="ml-2 rounded border border-primary px-1.5 text-xs text-primary" data-new-data>
			{t('study-new-data-mark')}
		</span>
	{/if}
{/snippet}

{#if securities}
	{#if securities.length === 0}
		<p class="mt-8">{t('watchlist-empty')}</p>
	{:else}
		{#if changes}
			<div class="mt-6 space-y-2">
				<p class="max-w-prose text-sm text-muted">{t('watchlist-update-hint')}</p>
				{#if selects}
					<!-- E04-REQ-111, 118 — each inactive one says why beside it; the one chosen says
					     that it works. -->
					<div class="flex flex-wrap items-center gap-x-3 gap-y-2">
						<Button
							class={button}
							label={t('watchlist-update-selection')}
							working={updating === 'selection'}
							workingLabel={t('button-updating')}
							reason={goingReason('selection') ??
								(selected.length === 0 ? t('button-reason-tick') : null)}
							onclick={() => updateRun('selection')}
						/>
						<Button
							class={button}
							label={t('watchlist-update-all')}
							working={updating === 'all'}
							workingLabel={t('button-updating')}
							reason={goingReason('all')}
							onclick={() => updateRun('all')}
						/>
					</div>
					<div role="alert">
						{#if refusedAt('run')}
							<p class="max-w-prose rounded bg-error-soft px-3 py-2 text-sm text-error" data-refusal>
								{refusedAt('run')?.text()}
							</p>
						{/if}
					</div>
					<div role="status">
						{#if outcome}<p class="text-sm" data-outcome>{outcome}</p>
						{:else if ended}
							<p class="text-sm" data-outcome>
								{t('watchlist-run-ended')}
								<a href="/provider" class="text-primary underline">{t('watchlist-run-ended-link')}</a>
							</p>
						{/if}
					</div>
				{/if}
			</div>
		{/if}
		<!-- Below 640 px, each security is a card, for reading (UX review, item 3). -->
		<ul class="mt-6 space-y-3 sm:hidden" aria-label={t('watchlist-title')}>
			{#each securities as line (line.symbol)}
				<li class="rounded-lg border border-line bg-white px-4 py-3 text-sm" data-card>
					{#if line.study}
						<!-- One link, its archiving included: two links to one study side by side say less. -->
						<a
							href="/studies/{line.study}"
							aria-label={line.study_archived ? `${line.symbol}, ${t('watchlist-study-archived')}` : undefined}
							class="font-medium text-primary underline-offset-4 hover:underline"
							>{line.symbol}{#if line.study_archived}<span
									class="ml-2 text-xs font-normal underline underline-offset-4"
									data-study-archived>{t('watchlist-study-archived')}</span
								>{/if}</a
						>
					{:else}
						<span class="font-medium">{line.symbol}</span>
					{/if}
					{#if line.company?.name}<span class="text-muted">· {line.company.name}</span>{/if}
					<dl class="mt-2 grid grid-cols-[auto_1fr] gap-x-3 gap-y-1">
						<dt class="text-muted">{t('watchlist-price')}</dt>
						<dd>
							{line.price
								? t(line.stale ? 'study-price-of-stale' : 'study-price-of', {
										value: amount(line.price.value),
										currency: line.price.currency,
										date: shortDay(line.price.date)
									})
								: t('watchlist-unknown')}
						</dd>
						<dt class="text-muted">{t('watchlist-zone')}</dt>
						<dd>{line.zone ? positionText(line.zone) : t('watchlist-unknown')}{@render waiting(line)}</dd>
					</dl>
					{#if line.not_found_since || line.last_update}
						<div class="mt-2">{@render lastUpdate(line)}</div>
					{/if}
					<WaitingSplits splits={line.open_splits} owner={line.symbol} archived={line.study_archived} {read} />
					{#if changes}
						<div class="mt-3 flex flex-wrap items-center gap-3">
							{#if selects}
								<label class="flex items-center gap-2">
									<input
										type="checkbox"
										checked={selected.includes(line.symbol)}
										onchange={(e) => toggle(line.symbol, e.currentTarget.checked)}
									/>
									{t('watchlist-select')}
									<span class="sr-only">{line.symbol}</span>
								</label>
							{/if}
							<Button
								class={button}
								label={t('watchlist-update')}
								ariaLabel={t('watchlist-update-of', { symbol: line.symbol })}
								working={updating === line.symbol}
								workingLabel={t('button-updating')}
								reason={lineReason(line.symbol)}
								onclick={() => updateOne(line.symbol)}
							/>
						</div>
						{@render lineRefusal(line.symbol)}
					{/if}
				</li>
			{/each}
		</ul>
		<div class="mt-8 overflow-x-auto max-sm:hidden">
			<table class="w-full rounded-lg border border-line bg-white text-left text-sm">
				<thead class="border-b border-line">
					<tr>
						{#if selects}
							<th scope="col" class="px-3 py-2"><span class="sr-only">{t('watchlist-select')}</span></th>
						{/if}
						<th scope="col" class="px-3 py-2">{t('watchlist-security')}</th>
						<th scope="col" class="px-3 py-2">{t('watchlist-price')}</th>
						<th scope="col" class="px-3 py-2">{t('watchlist-price-date')}</th>
						<th scope="col" class="px-3 py-2">{t('watchlist-zone')}</th>
						<th scope="col" class="px-3 py-2">{t('watchlist-added')}</th>
						{#if changes}
							<th scope="col" class="px-3 py-2"><span class="sr-only">{t('watchlist-remove')}</span></th>
						{/if}
					</tr>
				</thead>
				{#each securities as line (line.symbol)}
					<tbody class="border-b border-line last:border-b-0">
						<tr>
							{#if selects}
								<td class="px-3 py-2">
									<input
										type="checkbox"
										aria-label={t('watchlist-select-of', { symbol: line.symbol })}
										checked={selected.includes(line.symbol)}
										onchange={(e) => toggle(line.symbol, e.currentTarget.checked)}
									/>
								</td>
							{/if}
							<th scope="row" class="px-3 py-2 font-normal">
								{#if line.study}
									<!-- One link, its archiving included: two links to one study side by side
									     say less. -->
									<a
										href="/studies/{line.study}"
										aria-label={line.study_archived ? `${line.symbol}, ${t('watchlist-study-archived')}` : undefined}
										class="font-medium text-primary underline-offset-4 hover:underline"
										>{line.symbol}{#if line.study_archived}<span
												class="block text-xs font-normal underline underline-offset-4"
												data-study-archived>{t('watchlist-study-archived')}</span
											>{/if}</a
									>
								{:else}
									<span class="font-medium">{line.symbol}</span>
								{/if}
								{#if line.company?.name}<span class="block text-muted">{line.company.name}</span>{/if}
							</th>
							<td class="px-3 py-2 whitespace-nowrap">
								{line.price ? `${amount(line.price.value)} ${line.price.currency}` : t('watchlist-unknown')}
							</td>
							<td class="px-3 py-2 whitespace-nowrap">
								{line.price ? dateText(line, line.price.date) : t('watchlist-unknown')}
							</td>
							<td class="px-3 py-2">
								{line.zone ? positionText(line.zone) : t('watchlist-unknown')}{@render waiting(line)}
							</td>
							<td class="px-3 py-2 text-muted">
								{t('watchlist-added-by', { name: line.followed_by, date: shortMoment(line.followed_at) })}
							</td>
							{#if changes}
								<td class="px-3 py-2">
									<div class="flex flex-wrap items-center justify-end gap-2">
										<!-- Not on a phone, like every entry of this page: the cards above have
										     no such button (E03-REQ-203). -->
										{#if !line.study}
											<Button
												class="{button} whitespace-nowrap"
												label={t('watchlist-create-study')}
												ariaLabel={t('watchlist-create-study-of', { symbol: line.symbol })}
												working={creating === line.symbol}
												workingLabel={t('watchlist-creating-study')}
												reason={createReason(line)}
												onclick={() => createStudy(line.symbol)}
											/>
										{/if}
										<Button
											class="{button} whitespace-nowrap"
											label={t('watchlist-update')}
											ariaLabel={t('watchlist-update-of', { symbol: line.symbol })}
											working={updating === line.symbol}
											workingLabel={t('button-updating')}
											reason={lineReason(line.symbol)}
											onclick={() => updateOne(line.symbol)}
										/>
										<button
											type="button"
											class="{button} whitespace-nowrap"
											aria-label={t('watchlist-remove-of', { symbol: line.symbol })}
											onclick={() => stopFollowing(line.symbol)}>{t('watchlist-remove')}</button
										>
									</div>
								</td>
							{/if}
						</tr>
						<!-- A row of its own: the name of the line stays its symbol and its company. -->
						<tr class="splits">
							<td colspan={5 + (changes ? 1 : 0) + (selects ? 1 : 0)} class="px-3 pb-2">
								{@render lastUpdate(line)}
								{@render lineRefusal(line.symbol)}
								<WaitingSplits splits={line.open_splits} owner={line.symbol} archived={line.study_archived} {read} />
							</td>
						</tr>
					</tbody>
				{/each}
			</table>
		</div>
	{/if}
{/if}
