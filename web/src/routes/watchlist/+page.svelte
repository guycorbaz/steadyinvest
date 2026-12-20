<!-- E03-REQ-05, 07, 11 to 14 — fetch a company, follow it, and the securities followed. -->
<script lang="ts">
	import { onMount } from 'svelte';
	import * as server from '#lib/commands.ts';
	import Field from '#lib/Field.svelte';
	import Form from '#lib/Form.svelte';
	import WaitingSplits from '#lib/WaitingSplits.svelte';
	import { session } from '#lib/session.svelte.ts';
	import { amount, shortDay, shortMoment, t } from '#lib/text.svelte.ts';
	import { positionText } from '#lib/verdict.ts';

	let securities = $state<server.WatchedSecurity[] | null>(null);
	let refusal = $state<server.Refusal | null>(null);
	let done = $state<string | null>(null);
	let ticker = $state('');
	let found = $state<(server.Company & { symbol: string }) | null>(null);

	const changes = $derived(session.installation?.member?.access_level !== 'read_only');
	const button = 'rounded border border-field px-3 py-1 text-sm hover:bg-surface';

	async function read() {
		securities = (await server.readWatchlist()).securities;
	}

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

	onMount(async () => {
		refusal = await session.attempt(read);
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
	{#if done}<p class="mt-4 text-sm">{done}</p>{/if}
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

{#if securities}
	{#if securities.length === 0}
		<p class="mt-8">{t('watchlist-empty')}</p>
	{:else}
		<!-- Below 640 px, each security is a card, for reading (UX review, item 3). -->
		<ul class="mt-6 space-y-3 sm:hidden" aria-label={t('watchlist-title')}>
			{#each securities as line (line.symbol)}
				<li class="rounded-lg border border-line bg-white px-4 py-3 text-sm" data-card>
					{#if line.study}
						<a
							href="/studies/{line.study}"
							class="font-medium text-primary underline-offset-4 hover:underline">{line.symbol}</a
						>
					{:else}
						<span class="font-medium">{line.symbol}</span>
					{/if}
					{#if line.company?.name}<span class="text-muted">· {line.company.name}</span>{/if}
					<dl class="mt-2 grid grid-cols-[auto_1fr] gap-x-3 gap-y-1">
						<dt class="text-muted">{t('watchlist-price')}</dt>
						<dd>
							{line.price
								? t('study-price-of', {
										value: amount(line.price.value),
										currency: line.price.currency,
										date: shortDay(line.price.date)
									})
								: t('watchlist-unknown')}
						</dd>
						<dt class="text-muted">{t('watchlist-zone')}</dt>
						<dd>{line.zone ? positionText(line.zone) : t('watchlist-unknown')}</dd>
					</dl>
					<WaitingSplits splits={line.open_splits} owner={line.symbol} {read} />
				</li>
			{/each}
		</ul>
		<div class="mt-8 overflow-x-auto max-sm:hidden">
			<table class="w-full rounded-lg border border-line bg-white text-left text-sm">
				<thead class="border-b border-line">
					<tr>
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
							<th scope="row" class="px-3 py-2 font-normal">
								{#if line.study}
									<a
										href="/studies/{line.study}"
										class="font-medium text-primary underline-offset-4 hover:underline">{line.symbol}</a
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
								{line.price ? shortDay(line.price.date) : t('watchlist-unknown')}
							</td>
							<td class="px-3 py-2">{line.zone ? positionText(line.zone) : t('watchlist-unknown')}</td>
							<td class="px-3 py-2 text-muted">
								{t('watchlist-added-by', { name: line.followed_by, date: shortMoment(line.followed_at) })}
							</td>
							{#if changes}
								<td class="px-3 py-2 text-right">
									<button
										type="button"
										class={button}
										aria-label={t('watchlist-remove-of', { symbol: line.symbol })}
										onclick={() => stopFollowing(line.symbol)}>{t('watchlist-remove')}</button
									>
								</td>
							{/if}
						</tr>
						<!-- A row of its own: the name of the line stays its symbol and its company. -->
						<tr class="splits">
							<td colspan={changes ? 6 : 5} class="px-3 pb-2">
								<WaitingSplits splits={line.open_splits} owner={line.symbol} {read} />
							</td>
						</tr>
					</tbody>
				{/each}
			</table>
		</div>
	{/if}
{/if}
