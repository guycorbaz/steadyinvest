<!-- Epic 5, story 9 (E05-REQ-93, 99, 100, 101) — the portfolio's market value in CHF beside the
     cumulative net contributions, one point each Friday from the first entry and today. The server
     computes every point (E05-REQ-98); the page only places them, with the axis helpers of the
     study charts (`chart.ts`) on a linear CHF axis. The two series differ by line style, marker and
     legend words, never by colour alone: the value is a solid line with round points, the
     contributions a dashed line with square points; an incomplete point is hollow, a provisional
     one a diamond, where the value line breaks (INV-6: a waiting split is never a fall). Each point
     is reached by hover and by the keyboard (one stop, the arrow keys move along the points), with
     a tooltip that says its values. « Show the table » gives the same points as a table. -->
<script lang="ts">
	import type { HistoryPoint, IncompleteCause } from '#lib/commands.ts';
	import { amountDomain, amountTicks, runs, scale, yearStride } from '#lib/chart.ts';
	import Help from '#lib/Help.svelte';
	import { amount, shortDay, t } from '#lib/text.svelte.ts';

	type Props = {
		points: HistoryPoint[];
		/** A cause of an incomplete point, in the page's words. */
		causeText: (cause: IncompleteCause) => string;
	};
	let { points, causeText }: Props = $props();

	const W = 640;
	const H = 280;
	const left = 72;
	const right = W - 36;
	const top = 14;
	const bottom = H - 30;
	/** The width of a date label, in the units of the drawing. */
	const LABEL = 60;

	const id = $props.id();
	const num = Number;
	const domain = $derived(amountDomain(points.flatMap((p) => [num(p.value_chf), num(p.contributions_chf)])));
	const days = $derived(points.map((p) => Date.parse(`${p.date}T00:00:00Z`)));
	const x = (i: number) => {
		const first = days[0] ?? 0;
		const last = days.at(-1) ?? first;
		return last === first ? (left + right) / 2 : left + ((days[i]! - first) / (last - first)) * (right - left);
	};
	const y = (value: string) => (domain ? scale(domain, num(value), bottom, top) : bottom);

	/** Every how many points a date stands below the axis, so that labels never overlap. */
	const stride = $derived(points.length < 2 ? 1 : yearStride((right - left) / (points.length - 1), LABEL));

	function path(xy: [number, number][]): string {
		return xy.map(([px, py], i) => `${i === 0 ? 'M' : 'L'}${px.toFixed(1)},${py.toFixed(1)}`).join(' ');
	}
	const indexed = $derived(points.map((p, i) => ({ p, i })));
	/** The value line, broken at a provisional point. */
	const valueRuns = $derived(runs(indexed, ({ p }) => !p.provisional));

	const money = (value: string) => `${amount(value)} CHF`;
	const signed = (p: HistoryPoint) =>
		`${p.difference_kind === 'gain' ? '+' : ''}${amount(p.difference_chf)} CHF (${t(`portfolio-gain-${p.difference_kind}`)})`;
	const marks = (p: HistoryPoint) =>
		[
			p.provisional ? t('portfolio-chart-point-provisional') : null,
			p.incomplete ? t('portfolio-chart-point-incomplete') : null
		].filter((m) => m !== null);
	const pointText = (p: HistoryPoint) =>
		[
			t('portfolio-chart-point', {
				date: shortDay(p.date),
				value: money(p.value_chf),
				contributions: money(p.contributions_chf),
				difference: signed(p)
			}),
			...marks(p),
			...p.causes.map(causeText)
		].join('; ');
	const end = (p: HistoryPoint) =>
		t('portfolio-chart-end', {
			date: shortDay(p.date),
			value: money(p.value_chf),
			contributions: money(p.contributions_chf)
		});
	/** E05-REQ-100 — the accessible name gives the first and the last point in words. */
	const label = $derived(
		points.length === 0
			? t('portfolio-chart-title')
			: t('portfolio-chart-label', {
					chart: t('portfolio-chart-title'),
					first: end(points[0]!),
					last: end(points.at(-1)!)
				})
	);

	/** The point the keyboard is on, and the one the pointer or the focus shows. */
	let active = $state(-1);
	let shown = $state<number | null>(null);
	let marks_ = $state<(SVGGElement | null)[]>([]);
	const current = $derived(active < 0 || active >= points.length ? points.length - 1 : active);

	function move(event: KeyboardEvent) {
		const keys: Record<string, number> = {
			ArrowRight: current + 1,
			ArrowUp: current + 1,
			ArrowLeft: current - 1,
			ArrowDown: current - 1,
			Home: 0,
			End: points.length - 1
		};
		const next = keys[event.key];
		if (next === undefined) return;
		event.preventDefault();
		active = Math.max(0, Math.min(points.length - 1, next));
		shown = active;
		marks_[active]?.focus();
	}

	let table = $state(false);
</script>

<section aria-labelledby="{id}-title" class="mt-8" data-value-chart>
	<!-- The section is named by the title alone, not by the help beside it. -->
	<h2 class="flex items-center gap-1 text-lg font-semibold">
		<span id="{id}-title">{t('portfolio-chart-title')}</span><Help label={t('portfolio-chart-title')} key="help-portfolio-chart" />
	</h2>
	{#if points.length > 0 && domain}
		<p class="mt-1 max-w-2xl text-sm text-muted">{t('portfolio-chart-hint')}</p>
		<div class="relative mt-2 w-full max-w-3xl">
			<svg viewBox="0 0 {W} {H}" class="w-full select-none" role="group" aria-label={label} data-chart>
				<g aria-hidden="true" class="axis">
					{#each amountTicks(domain) as tick (tick)}
						<line x1={left} x2={right} y1={y(String(tick))} y2={y(String(tick))} class="grid" />
						<text x={left - 6} y={y(String(tick)) + 4} text-anchor="end">{amount(String(tick))}</text>
					{/each}
					{#each points as p, i (p.date)}
						{#if i % stride === 0 || i === points.length - 1}
							{#if i === points.length - 1 || points.length - 1 - i >= stride}
								<text x={x(i)} y={bottom + 18} text-anchor="middle">{shortDay(p.date)}</text>
							{/if}
						{/if}
					{/each}
				</g>
				<g aria-hidden="true">
					<path d={path(points.map((p, i) => [x(i), y(p.contributions_chf)]))} class="contributions" />
					{#each valueRuns as run, r (r)}
						<path d={path(run.map(({ p, i }) => [x(i), y(p.value_chf)]))} class="value" />
					{/each}
				</g>
				{#each points as p, i (p.date)}
					<!-- A point of a chart: one stop for the keyboard, whose arrow keys move along the
					     points (the tooltip follows), its values in its name. -->
					<!-- svelte-ignore a11y_no_noninteractive_tabindex, a11y_no_noninteractive_element_interactions -->
					<g
						bind:this={marks_[i]}
						role="img"
						tabindex={i === current ? 0 : -1}
						aria-label={pointText(p)}
						class="point"
						data-point={p.date}
						data-incomplete={p.incomplete || undefined}
						data-provisional={p.provisional || undefined}
						onfocus={() => {
							active = i;
							shown = i;
						}}
						onblur={() => (shown = null)}
						onpointerenter={() => (shown = i)}
						onpointerleave={() => (shown = null)}
						onkeydown={move}
					>
						<rect x={x(i) - 3.5} y={y(p.contributions_chf) - 3.5} width="7" height="7" class="mark contribution" />
						{#if p.provisional}
							{@const px = x(i)}
							{@const py = y(p.value_chf)}
							<path d="M{px},{py - 5} L{px + 5},{py} L{px},{py + 5} L{px - 5},{py} Z" class="mark" />
						{:else}
							<circle cx={x(i)} cy={y(p.value_chf)} r="3.5" class="mark" class:hollow={p.incomplete} />
						{/if}
						<!-- A wider target for the pointer. -->
						<rect x={x(i) - 6} y={top} width="12" height={bottom - top} class="target" />
					</g>
				{/each}
			</svg>
			{#if shown !== null && points[shown]}
				{@const p = points[shown]!}
				<div
					role="tooltip"
					class="pointer-events-none absolute z-10 w-64 max-w-[80vw] rounded border border-line bg-white px-3 py-2 text-xs shadow"
					style="left: {Math.min(70, Math.max(0, (x(shown) / W) * 100 - 20))}%; top: {Math.max(0, (Math.min(y(p.value_chf), y(p.contributions_chf)) / H) * 100 - 38)}%"
					data-tooltip
				>
					<p class="font-medium">{shortDay(p.date)}</p>
					<p>{t('portfolio-chart-tip-value', { value: money(p.value_chf) })}</p>
					<p>{t('portfolio-chart-tip-contributions', { contributions: money(p.contributions_chf) })}</p>
					<p>{t('portfolio-chart-tip-difference', { difference: signed(p) })}</p>
					{#each marks(p) as m (m)}<p class="font-medium">{m}</p>{/each}
					{#each p.causes as c, k (k)}<p>{causeText(c)}</p>{/each}
				</div>
			{/if}
		</div>
		<p class="mt-1 flex flex-wrap gap-x-4 gap-y-1 text-sm text-muted" data-chart-legend>
			<span><span aria-hidden="true">━●━ </span>{t('portfolio-chart-legend-value')}</span>
			<span><span aria-hidden="true">╍■╍ </span>{t('portfolio-chart-legend-contributions')}</span>
			<span><span aria-hidden="true">○ </span>{t('portfolio-chart-legend-incomplete')}</span>
			<span><span aria-hidden="true">◆ </span>{t('portfolio-chart-legend-provisional')}</span>
		</p>
		<button
			type="button"
			class="mt-2 rounded border border-line bg-white px-3 py-1 text-sm"
			aria-expanded={table}
			aria-controls="{id}-table"
			onclick={() => (table = !table)}
			data-show-table
		>
			{table ? t('portfolio-chart-hide-table') : t('portfolio-chart-show-table')}
		</button>
		<div id="{id}-table" class="mt-2 max-w-full overflow-x-auto" hidden={!table}>
			{#if table}
				<table class="text-sm" data-chart-table>
					<caption class="text-left font-medium">{t('portfolio-chart-table')}</caption>
					<thead>
						<tr class="border-b border-line">
							<th scope="col" class="px-2 py-1 text-left">{t('portfolio-chart-col-date')}</th>
							<th scope="col" class="px-2 py-1 text-right">{t('portfolio-chart-value')}</th>
							<th scope="col" class="px-2 py-1 text-right">{t('portfolio-chart-contributions')}</th>
							<th scope="col" class="px-2 py-1 text-right">{t('portfolio-chart-col-difference')}</th>
							<th scope="col" class="px-2 py-1 text-left">{t('portfolio-chart-col-causes')}</th>
						</tr>
					</thead>
					<tbody>
						{#each points as p (p.date)}
							<tr class="border-b border-line align-top" data-row={p.date}>
								<th scope="row" class="px-2 py-1 text-left font-normal whitespace-nowrap">{shortDay(p.date)}</th>
								<td class="px-2 py-1 text-right whitespace-nowrap" data-cell="value">{money(p.value_chf)}</td>
								<td class="px-2 py-1 text-right whitespace-nowrap" data-cell="contributions">{money(p.contributions_chf)}</td>
								<td class="px-2 py-1 text-right whitespace-nowrap" data-cell="difference">{signed(p)}</td>
								<td class="px-2 py-1" data-cell="causes">
									{#if p.causes.length === 0}
										{t('portfolio-chart-complete')}
									{:else}
										{[...marks(p), ...p.causes.map(causeText)].join('; ')}
									{/if}
								</td>
							</tr>
						{/each}
					</tbody>
				</table>
			{/if}
		</div>
	{/if}
</section>

<style>
	.axis text {
		font-size: 11px;
		fill: var(--color-muted);
	}
	.grid {
		stroke: var(--color-line);
		stroke-width: 0.6;
	}
	.value {
		fill: none;
		stroke: var(--color-ink);
		stroke-width: 2;
	}
	.contributions {
		fill: none;
		stroke: var(--color-muted);
		stroke-width: 1.5;
		stroke-dasharray: 6 4;
	}
	.mark {
		fill: var(--color-ink);
		stroke: var(--color-ink);
		stroke-width: 1.2;
	}
	.mark.contribution {
		fill: var(--color-muted);
		stroke: var(--color-muted);
	}
	.mark.hollow {
		fill: var(--color-surface);
	}
	.target {
		fill: transparent;
	}
	.point:focus {
		outline: none;
	}
	.point:focus .mark {
		stroke-width: 3;
	}
	.point:focus-visible .target {
		stroke: var(--color-primary);
		stroke-width: 1;
	}
</style>
