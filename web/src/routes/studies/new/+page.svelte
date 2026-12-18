<!-- E03-REQ-16 to 19 — a new study from a fetch, or empty for figures typed by hand. A security
     that has a study opens it instead. -->
<script lang="ts">
	import { goto } from '$app/navigation';
	import * as server from '#lib/commands.ts';
	import Field from '#lib/Field.svelte';
	import Form from '#lib/Form.svelte';
	import { session } from '#lib/session.svelte.ts';
	import { t } from '#lib/text.svelte.ts';

	let ticker = $state('');
	let found = $state<(server.Company & { symbol: string }) | null>(null);
	let emptyTicker = $state('');
	let currency = $state('');
	let name = $state('');
	const changes = $derived(session.installation?.member?.access_level !== 'read_only');

	const open = (id: string) => goto(`/studies/${id}`);

	/** A failure keeps the ticker in its field (E03-REQ-07). */
	async function lookUp() {
		found = null;
		const company = await server.lookUp(ticker);
		if (company.study) return open(company.study);
		found = company;
	}

	async function create() {
		if (!found) return;
		await open((await server.createStudy({ ticker: found.symbol })).id);
	}

	async function createEmpty() {
		const study = { ticker: emptyTicker, empty: true, currency, company_name: name };
		await open((await server.createStudy(study)).id);
	}
</script>

<svelte:head><title>{t('studies-new')} · {t('app-name')}</title></svelte:head>

<h1 class="text-2xl font-semibold">{t('studies-new')}</h1>
{#if !changes}
	<p class="mt-4">{t('error-not-allowed')}</p>
{:else}
	<section class="mt-6 max-w-md space-y-4" aria-labelledby="from-fetch">
		<h2 id="from-fetch" class="text-lg font-semibold">{t('studies-from-fetch')}</h2>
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
				<h3 class="font-semibold">{found.name ?? found.symbol}</h3>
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
				<Form action={t('studies-create')} send={create} />
			</div>
		{/if}
	</section>

	<section class="mt-10 max-w-md space-y-4" aria-labelledby="empty">
		<h2 id="empty" class="text-lg font-semibold">{t('studies-empty-study')}</h2>
		<p class="text-sm text-muted">{t('studies-empty-explanation')}</p>
		<Form action={t('studies-create-empty')} send={createEmpty}>
			<!-- Its own label: two fields of the page never share one (UX review, item 15). -->
			<Field
				label={t('studies-empty-ticker')}
				bind:value={emptyTicker}
				autocomplete="off"
				autocapitalize="characters"
				spellcheck="false"
			/>
			<Field
				label={t('studies-currency')}
				hint={t('studies-currency-hint')}
				bind:value={currency}
				required={false}
				autocomplete="off"
				autocapitalize="characters"
				spellcheck="false"
			/>
			<Field label={t('studies-company-name')} bind:value={name} required={false} autocomplete="off" />
		</Form>
	</section>
{/if}
