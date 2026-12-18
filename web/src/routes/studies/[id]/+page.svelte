<!-- E03-REQ-21 to 30 — a study opens for reading, as the SSG form: the header, then sections 1 to 5,
     each foldable with a summary line. Every figure comes from the server (AD-10): this page only
     changes the separators of the numbers. -->
<script lang="ts">
	import { page } from '$app/state';
	import * as server from '#lib/commands.ts';
	import { session } from '#lib/session.svelte.ts';
	import { amount, shortDay, shortMoment, t } from '#lib/text.svelte.ts';

	type Kind = server.YearlyKind;
	const id = $derived(page.params.id ?? '');

	let study = $state<server.Study | null>(null);
	let refusal = $state<server.Refusal | null>(null);
	let done = $state<string | null>(null);
	let refreshing = $state(false);
	let folded = $state<number[]>([]);
	let opened = $state<{ year: number; kind: Kind; cell: server.FactCell } | null>(null);
	const changes = $derived(session.installation?.member?.access_level !== 'read_only');
	const f = $derived(study?.figures ?? null);

	const none = () => t('study-none');
	/** A figure from the server in the member's number format, or "—". */
	const n = (value: string | null | undefined) => (value == null ? none() : amount(value));
	const pct = (value: string | null | undefined) => (value == null ? none() : `${amount(value)} %`);

	async function read() {
		study = await server.readStudy(id);
		folded = study.folded;
	}

	$effect(() => {
		if (!id) return;
		opened = null;
		done = null;
		session.attempt(read).then((r) => (refusal = r));
	});

	async function refresh() {
		if (refreshing) return;
		refreshing = true;
		done = null;
		refusal = await session.attempt(async () => {
			await server.refreshPrice(id);
			await read();
			done = t('study-price-refreshed');
		});
		refreshing = false;
	}

	/** The fold state is kept for this member and this study (E03-REQ-22). */
	async function toggle(section: number) {
		const before = folded;
		const fold = !folded.includes(section);
		folded = fold ? [...folded, section] : folded.filter((s) => s !== section);
		const failed = await session.attempt(() => server.saveFold(id, section, fold));
		// The page shows only what the server kept.
		if (failed) {
			folded = before;
			refusal = failed;
		}
	}

	function kindName(kind: Kind): string {
		switch (kind) {
			case 'sales':
				return t('study-kind-sales');
			case 'eps':
				return t('study-kind-eps');
			case 'high_price':
				return t('study-kind-high-price');
			case 'low_price':
				return t('study-kind-low-price');
			case 'dividend_per_share':
				return t('study-kind-dividend');
			case 'pre_tax_profit':
				return t('study-kind-pre-tax-profit');
			case 'book_value_per_share':
				return t('study-kind-book-value');
		}
	}

	function sourceName(cell: { source: 'provider' | 'typed'; provider?: string }): string {
		return cell.source === 'typed' ? t('study-source-typed') : t('study-source-provider');
	}

	function lineText(line: server.Line): string {
		if ('growth' in line) {
			return t('study-line', {
				growth: amount(line.growth),
				spread: amount(line.spread),
				first: String(line.first),
				last: String(line.last)
			});
		}
		if (line.reason === 'not_positive') return t('study-line-not-positive', { year: String(line.year) });
		if (line.reason === 'too_few_years') return t('study-line-too-few-years', { kept: line.kept });
		return t('study-line-out-of-range');
	}

	function trendText(trend: server.Trend): string {
		if (trend === 'up') return t('study-trend-up');
		if (trend === 'even') return t('study-trend-even');
		if (trend === 'down') return t('study-trend-down');
		return none();
	}

	function ratioText(ratio: server.Figures['s4']['ratio']): string {
		if (ratio.kind === 'ratio') return amount(ratio.value);
		if (ratio.kind === 'unbounded') return '∞';
		return none();
	}

	function stateText(state: server.Study['state']): string {
		if (state === 'validated') return t('study-state-validated');
		if (state === 'changed') return t('study-state-changed');
		return t('study-state-draft');
	}

	const sections = $derived([
		{ number: 1, title: t('study-s1-title') },
		{ number: 2, title: t('study-s2-title') },
		{ number: 3, title: t('study-s3-title') },
		{ number: 4, title: t('study-s4-title') },
		{ number: 5, title: t('study-s5-title') }
	]);

	/** The line shown in place of a folded section. */
	function summary(section: number): string {
		if (!f) return t('study-figures-unavailable');
		switch (section) {
			case 1:
				return t('study-s1-summary', { sales: pct(f.s1.sales_growth), eps: pct(f.s1.eps_growth) });
			case 2:
				return t('study-s2-summary', { a: pct(f.s2.avg_a), b: pct(f.s2.avg_b) });
			case 3:
				return t('study-s3-summary', { average: n(f.s3.avg_pe), current: n(f.s3.current_pe) });
			case 4:
				return t('study-s4-summary', {
					high: n(f.s4.forecast_high),
					low: n(f.s4.forecast_low),
					ratio: ratioText(f.s4.ratio)
				});
			default:
				return t('study-s5-summary', { total: pct(f.s5.total_return) });
		}
	}

	const cellClass =
		'w-full rounded px-1 py-0.5 text-right tabular-nums hover:bg-surface aria-[pressed=true]:bg-primary/10';
	const th = 'px-2 py-1 text-right font-medium';
	const td = 'px-2 py-1 text-right tabular-nums';
</script>

<svelte:head>
	<title>{study ? (study.company_name ?? study.symbol) : t('studies-title')} · {t('app-name')}</title>
</svelte:head>

<div role="alert">
	{#if refusal}
		<p class="mb-4 rounded bg-error-soft px-3 py-2 text-sm text-error">{refusal.text()}</p>
	{/if}
</div>
<div role="status">
	{#if done}<p class="mb-4 text-sm">{done}</p>{/if}
</div>

{#if study}
	<!-- Header of the form -->
	<header class="rounded-lg border border-line bg-white px-4 py-3">
		<div class="flex flex-wrap items-start justify-between gap-4">
			<div>
				<p class="text-sm text-muted">{t('study-form-title')}</p>
				<h1 class="text-2xl font-semibold">{study.company_name ?? study.symbol}</h1>
			</div>
			<p class="rounded border border-field px-2 py-1 text-sm">{stateText(study.state)}</p>
		</div>
		<dl class="mt-3 grid grid-cols-[auto_1fr] gap-x-4 gap-y-1 text-sm sm:grid-cols-[auto_1fr_auto_1fr]">
			<dt class="text-muted">{t('watchlist-symbol')}</dt>
			<dd>{study.symbol}</dd>
			<dt class="text-muted">{t('watchlist-exchange')}</dt>
			<dd>{study.exchange ?? none()}</dd>
			<dt class="text-muted">{t('watchlist-quote-currency')}</dt>
			<dd>{study.quote_currency}</dd>
			<dt class="text-muted">{t('watchlist-statement-currency')}</dt>
			<dd>{study.statement_currency ?? none()}</dd>
			<dt class="text-muted">{t('study-price')}</dt>
			<dd>
				{#if study.price}
					{t('study-price-of', {
						value: amount(study.price.value),
						currency: study.price.currency,
						date: shortDay(study.price.date)
					})}
				{:else}
					{none()}
				{/if}
			</dd>
			<dt class="text-muted">{t('study-trailing-eps')}</dt>
			<dd>
				{#if study.trailing_eps}
					{t('study-trailing-eps-of', {
						value: amount(study.trailing_eps.value),
						currency: study.trailing_eps.currency,
						end: shortDay(study.trailing_eps.end)
					})}
				{:else}
					{none()}
				{/if}
			</dd>
			<dt class="text-muted">{t('study-prepared')}</dt>
			<dd>{t('study-prepared-by', { name: study.created_by, date: shortMoment(study.created_at) })}</dd>
		</dl>
		{#if study.statement_currency && study.statement_currency !== study.quote_currency}
			<p class="mt-3 text-sm">
				{t('study-currencies-differ', {
					statements: study.statement_currency,
					quote: study.quote_currency
				})}
			</p>
		{/if}
		{#if changes}
			<button
				type="button"
				onclick={refresh}
				disabled={refreshing}
				class="mt-3 rounded border border-field px-3 py-1 text-sm hover:bg-surface disabled:opacity-60"
			>
				{t('study-refresh-price')}
			</button>
		{/if}
	</header>

	{#if !f}
		<p class="mt-4 text-sm">{t('study-figures-unavailable')}</p>
	{:else if f.low_confidence}
		<p class="mt-4 text-sm">{t('study-low-confidence')}</p>
	{/if}

	{#each sections as section (section.number)}
		{@const isFolded = folded.includes(section.number)}
		<section class="mt-6 rounded-lg border border-line bg-white" aria-labelledby="s{section.number}-title">
			<h2 id="s{section.number}-title" class="text-lg font-semibold">
				<button
					type="button"
					class="flex w-full items-center gap-2 px-4 py-3 text-left"
					aria-expanded={!isFolded}
					aria-controls="s{section.number}-body"
					onclick={() => toggle(section.number)}
				>
					<span aria-hidden="true" class="w-4 text-muted">{isFolded ? '▸' : '▾'}</span>
					{section.number}. {section.title}
				</button>
			</h2>
			<!-- The element that the title controls stays, folded or not. -->
			<div id="s{section.number}-body">
			{#if isFolded}
				<p class="px-4 pb-3 text-sm text-muted">{summary(section.number)}</p>
			{:else}
				<div class="overflow-x-auto px-4 pb-4 text-sm">
					{#if section.number === 1}
						{#if f}
							<dl class="grid grid-cols-[auto_1fr] gap-x-4 gap-y-1">
								<dt>{t('study-s1-historical-sales')}</dt>
								<dd>{pct(f.s1.sales_growth)} · {lineText(f.s1.sales_line)}</dd>
								<dt>{t('study-s1-projected-sales')}</dt>
								<dd>{pct(f.s1.projected_sales_growth)}</dd>
								<dt>{t('study-s1-historical-eps')}</dt>
								<dd>{pct(f.s1.eps_growth)} · {lineText(f.s1.eps_line)}</dd>
								<dt>{t('study-s1-projected-eps')}</dt>
								<dd>{pct(f.s1.projected_eps_growth)}</dd>
							</dl>
						{/if}
						<h3 class="mt-4 font-semibold">{t('study-facts')}</h3>
						{#if study.years.length === 0}
							<p class="mt-2">{t('study-no-facts')}</p>
						{:else}
							<p class="mt-1 text-muted">
								{t('study-facts-hint', { mark: t('study-mark-provider') })}
							</p>
							<table class="mt-2 w-full border-collapse">
								<thead class="border-b border-line">
									<tr>
										<th scope="col" class="px-2 py-1 text-left font-medium">{t('study-year')}</th>
										{#each server.YEARLY_KINDS as kind (kind)}
											<th scope="col" class={th}>{kindName(kind)}</th>
										{/each}
									</tr>
								</thead>
								<tbody class="divide-y divide-line">
									{#each study.years as year (year.year)}
										<tr>
											<th scope="row" class="px-2 py-1 text-left font-medium">{year.year}</th>
											{#each server.YEARLY_KINDS as kind (kind)}
												{@const cell = year.cells[kind]}
												<td class="px-1 py-0.5">
													{#if cell}
														<button
															type="button"
															class={cellClass}
															aria-pressed={opened?.year === year.year && opened?.kind === kind}
															onclick={() => (opened = { year: year.year, kind, cell })}
														>
															{amount(cell.value)}<sup aria-hidden="true" class="ml-0.5 text-[0.6rem] text-muted"
																>{cell.source === 'typed'
																	? t('study-mark-typed')
																	: t('study-mark-provider')}</sup
															>
															<span class="sr-only"
																>{t('study-cell-label', {
																	figure: kindName(kind),
																	year: String(year.year),
																	source: sourceName(cell)
																})}</span
															>
														</button>
													{:else}
														<span class="block text-right text-muted italic">{t('study-missing')}</span>
													{/if}
												</td>
											{/each}
										</tr>
									{/each}
								</tbody>
							</table>
							<div aria-live="polite">
								{#if opened}
									<section
										class="mt-3 rounded border border-field bg-surface px-3 py-2"
										aria-labelledby="details-title"
									>
										<div class="flex items-start justify-between gap-4">
											<h4 id="details-title" class="font-semibold">
												{t('study-details-title', {
													figure: kindName(opened.kind),
													year: String(opened.year)
												})}
											</h4>
											<button
												type="button"
												class="rounded border border-field px-2 text-sm hover:bg-white"
												onclick={() => (opened = null)}>{t('study-details-close')}</button
											>
										</div>
										<dl class="mt-2 grid grid-cols-[auto_1fr] gap-x-4 gap-y-1">
											<dt class="text-muted">{t('study-details-value')}</dt>
											<dd>{amount(opened.cell.exact)} {opened.cell.currency}</dd>
											<dt class="text-muted">{t('study-details-source')}</dt>
											<dd>{sourceName(opened.cell)}</dd>
											<dt class="text-muted">{t('study-details-date')}</dt>
											<dd>{shortMoment(opened.cell.at)}</dd>
											<dt class="text-muted">{t('study-details-author')}</dt>
											<dd>{opened.cell.author ?? none()}</dd>
											<dt class="text-muted">{t('study-details-earlier')}</dt>
											<dd>
												{#if opened.cell.earlier.length === 0}
													{t('study-details-no-earlier')}
												{:else}
													<ul>
														{#each opened.cell.earlier as earlier (earlier.revision)}
															<li>
																{t('study-details-earlier-value', {
																	value: amount(earlier.value),
																	currency: earlier.currency,
																	date: shortMoment(earlier.at),
																	name: earlier.author ?? none()
																})}
															</li>
														{/each}
													</ul>
												{/if}
											</dd>
										</dl>
									</section>
								{/if}
							</div>
						{/if}
					{:else if !f}
						<p>{t('study-figures-unavailable')}</p>
					{:else if section.number === 2}
						<table class="w-full border-collapse">
							<thead class="border-b border-line">
								<tr>
									<th scope="col" class="px-2 py-1 text-left font-medium">{t('study-year')}</th>
									<th scope="col" class={th}>{t('study-s2-a')}</th>
									<th scope="col" class={th}>{t('study-s2-b')}</th>
								</tr>
							</thead>
							<tbody class="divide-y divide-line">
								{#each f.s2.rows as row (row.year)}
									<tr>
										<th scope="row" class="px-2 py-1 text-left font-medium">{row.year}</th>
										<td class={td}>{n(row.a)}</td>
										<td class={td}>{n(row.b)}</td>
									</tr>
								{/each}
								<tr>
									<th scope="row" class="px-2 py-1 text-left font-medium">
										{t('study-average')}
									</th>
									<td class={td}>
										{n(f.s2.avg_a)}
										<span class="block text-xs text-muted">{t('study-years', { years: f.s2.avg_a_years })}</span>
									</td>
									<td class={td}>
										{n(f.s2.avg_b)}
										<span class="block text-xs text-muted">{t('study-years', { years: f.s2.avg_b_years })}</span>
									</td>
								</tr>
								<tr>
									<th scope="row" class="px-2 py-1 text-left font-medium">{t('study-trend')}</th>
									<td class={td}>{trendText(f.s2.trend_a)}</td>
									<td class={td}>{trendText(f.s2.trend_b)}</td>
								</tr>
							</tbody>
						</table>
						<p class="mt-2 text-muted">{t('study-s2-legend')}</p>
					{:else if section.number === 3}
						<table class="w-full border-collapse">
							<thead class="border-b border-line">
								<tr>
									<th scope="col" class="px-2 py-1 text-left font-medium">{t('study-year')}</th>
									<th scope="col" class={th}>{t('study-s3-a')}</th>
									<th scope="col" class={th}>{t('study-s3-b')}</th>
									<th scope="col" class={th}>{t('study-s3-c')}</th>
									<th scope="col" class={th}>{t('study-s3-d')}</th>
									<th scope="col" class={th}>{t('study-s3-e')}</th>
									<th scope="col" class={th}>{t('study-s3-f')}</th>
									<th scope="col" class={th}>{t('study-s3-g')}</th>
									<th scope="col" class={th}>{t('study-s3-h')}</th>
								</tr>
							</thead>
							<tbody class="divide-y divide-line">
								{#each f.s3.rows as row (row.year)}
									<tr>
										<th scope="row" class="px-2 py-1 text-left font-medium">{row.year}</th>
										<td class={td}>{n(row.a)}</td>
										<td class={td}>{n(row.b)}</td>
										<td class={td}>{n(row.c)}</td>
										<td class={td}>{n(row.d)}</td>
										<td class={td}>{n(row.e)}</td>
										<td class={td}>{n(row.f)}</td>
										<td class={td}>{n(row.g)}</td>
										<td class={td}>{n(row.h)}</td>
									</tr>
								{/each}
								<tr>
									<th scope="row" class="px-2 py-1 text-left font-medium">{t('study-average')}</th>
									<td class={td}></td>
									<td class={td}></td>
									<td class={td}></td>
									<td class={td}>{n(f.s3.avg_d)}</td>
									<td class={td}>{n(f.s3.avg_e)}</td>
									<td class={td}></td>
									<td class={td}>{n(f.s3.avg_g)}</td>
									<td class={td}>{n(f.s3.avg_h)}</td>
								</tr>
							</tbody>
						</table>
						<dl class="mt-3 grid grid-cols-[auto_1fr] gap-x-4 gap-y-1">
							<dt>{t('study-s3-average-pe')}</dt>
							<dd>{n(f.s3.avg_pe)}</dd>
							<dt>{t('study-s3-current-pe')}</dt>
							<dd>{n(f.s3.current_pe)}</dd>
							<dt>{t('study-s3-relative-value')}</dt>
							<dd>{pct(f.s3.relative_value)}</dd>
						</dl>
					{:else if section.number === 4}
						<dl class="grid grid-cols-[auto_1fr] gap-x-4 gap-y-1">
							<dt>{t('study-s4-a')}</dt>
							<dd>
								{t('study-s4-a-value', {
									pe: n(f.s4.high_pe),
									eps: n(f.s4.high_eps),
									high: n(f.s4.forecast_high)
								})}
							</dd>
							<dt>{t('study-s4-b')}</dt>
							<dd>
								<ul>
									<li>{t('study-s4-b-a', { pe: n(f.s4.low_pe), eps: n(f.s4.low_eps), value: n(f.s4.candidates.a) })}{f.s4.option === 'a' ? ` · ${t('study-s4-chosen')}` : ''}</li>
									<li>{t('study-s4-b-b', { value: n(f.s4.candidates.b) })}{f.s4.option === 'b' ? ` · ${t('study-s4-chosen')}` : ''}</li>
									<li>{t('study-s4-b-c', { value: n(f.s4.candidates.c) })}{f.s4.option === 'c' ? ` · ${t('study-s4-chosen')}` : ''}</li>
									<li>{t('study-s4-b-d', { value: n(f.s4.candidates.d) })}{f.s4.option === 'd' ? ` · ${t('study-s4-chosen')}` : ''}</li>
								</ul>
							</dd>
							<dt>{t('study-s4-low')}</dt>
							<dd>{n(f.s4.forecast_low)}</dd>
							<dt>{t('study-s4-c')}</dt>
							<dd>
								{#if f.s4.zones}
									{t('study-s4-c-value', {
										low: amount(f.s4.zones.low),
										lower: amount(f.s4.zones.buy_top),
										upper: amount(f.s4.zones.hold_top),
										high: amount(f.s4.zones.high)
									})}
								{:else}
									{t('study-s4-c-none')}
								{/if}
							</dd>
							<dt>{t('study-s4-d')}</dt>
							<dd>{ratioText(f.s4.ratio)}</dd>
							<dt>{t('study-s4-e')}</dt>
							<dd>{pct(f.s4.target)}</dd>
						</dl>
					{:else}
						<dl class="grid grid-cols-[auto_1fr] gap-x-4 gap-y-1">
							<dt>{t('study-s5-present-yield')}</dt>
							<dd>{pct(f.s5.present_yield)}</dd>
							<dt>{t('study-s5-average-yield')}</dt>
							<dd>{pct(f.s5.avg_yield)}</dd>
							<dt>{t('study-s5-average-eps')}</dt>
							<dd>{n(f.s5.avg_eps)}</dd>
							<dt>{t('study-s5-average-dividend')}</dt>
							<dd>{n(f.s5.avg_dividend)}</dd>
							<dt>{t('study-s5-appreciation')}</dt>
							<dd>{pct(f.s5.appreciation)}</dd>
							<dt>{t('study-s5-annual-appreciation')}</dt>
							<dd>{pct(f.s5.annual_appreciation)}</dd>
							<dt>{t('study-s5-total-return')}</dt>
							<dd>{pct(f.s5.total_return)}</dd>
						</dl>
					{/if}
				</div>
			{/if}
			</div>
		</section>
	{/each}
{:else if !refusal}
	<p role="status" class="py-10 text-center text-muted">{t('loading')}</p>
{/if}
