<!-- E03-REQ-83 to 89 — the chart of section 1, as on the NAIC form: sales, earnings per share and
     the yearly price range on a semi-log scale, where equal slopes are equal growth. Each growth
     runs dashed from the latest point of its line to the horizon; while it is not judged it is
     dotted and labelled "Proposed" (AD-6). The lock holder drags the growth lines or moves them
     with the arrow keys. Only zones carry colour: lines differ by weight, dash and marks
     (screens, section 1). A table gives the same values to screen readers. -->
<script lang="ts">
	import type { Chart, LineJudgment } from '#lib/commands.ts';
	import { growthAt, logDomain, logTicks, runs, scale, snap, valueAt } from '#lib/chart.ts';
	import { amount, t } from '#lib/text.svelte.ts';
	import LineHandle from './LineHandle.svelte';

	type Growth = 'projected_sales_growth_pct' | 'projected_eps_growth_pct';
	type Props = {
		/** The chart shown: the stored study, or a preview while a line moves. */
		chart: Chart;
		/** The chart of the stored study: the scale stays still while a line moves. */
		frame: Chart;
		/** The growth each line shows: moved, judged, or `null` while only proposed. */
		values: Record<Growth, string | null>;
		editing: boolean;
		names: Record<Growth, string>;
		onmove: (field: LineJudgment, value: string) => void;
		onsettle: (field: LineJudgment, value: string) => void;
		onabandon?: () => void;
	};
	let { chart, frame, values, editing, names, onmove, onsettle, onabandon }: Props = $props();

	const W = 640;
	const H = 340;
	const left = 56;
	const right = W - 64;
	const top = 14;
	const bottom = H - 30;
	const FAN = [5, 10, 15, 20, 25, 30];

	const num = (v: string | null | undefined) => (v == null ? NaN : Number(v));
	const lines = [
		{ field: 'projected_sales_growth_pct', key: 'sales' },
		{ field: 'projected_eps_growth_pct', key: 'eps' }
	] as const;

	const domain = $derived.by(() => {
		const values: number[] = [];
		for (const y of frame.series) {
			values.push(num(y.sales), num(y.eps), num(y.high_price), num(y.low_price));
		}
		for (const p of [frame.sales, frame.eps]) {
			if (p) values.push(num(p.from.value), num(p.to.value));
		}
		return logDomain(values);
	});
	const first = $derived(chart.series[0]?.year ?? 0);
	const last = $derived(chart.horizon ?? chart.series.at(-1)?.year ?? first);
	const x = (year: number) =>
		left + ((year - first + 0.5) / (last - first + 1)) * (right - left);
	const y = (value: number) => (domain ? scale(domain, value, bottom, top) : bottom);
	/** Inside the scale: a dragged end never leaves the chart. */
	const clamp = (value: number) =>
		domain ? Math.min(domain.hi, Math.max(domain.lo, value)) : value;

	function polyline(points: [number, number][]): string {
		return points.map(([px, py], i) => `${i === 0 ? 'M' : 'L'}${px.toFixed(1)},${py.toFixed(1)}`).join(' ');
	}

	type Point = Chart['series'][number];
	/** The points of a series: x, y, and whether the figure was typed by hand (E03-REQ-139). */
	function history(key: 'sales' | 'eps'): [number, number, boolean][] {
		return chart.series
			.filter((s) => num(s[key]) > 0)
			.map((s) => [x(s.year), y(num(s[key])), s.typed.includes(key)]);
	}

	/** The line of a series, broken at each year without a value (E03-REQ-125). */
	function path(key: 'sales' | 'eps'): string {
		return runs(chart.series, (s: Point) => num(s[key]) > 0)
			.map((run) => polyline(run.map((s) => [x(s.year), y(num(s[key]))])))
			.join(' ');
	}

	// A point typed by hand: the hollow shape of its own series (E03-REQ-139, review of PR #337),
	// a square for the sales, a circle for the EPS, a narrow bar for an end of the price range.
	const anyTyped = $derived(chart.series.some((s) => s.typed.length > 0));

	/** A projection as drawn: its start, the growth shown, and where that growth leads. */
	const projections = $derived(
		lines.flatMap(({ field, key }) => {
			const p = chart[key];
			if (!p || !domain) return [];
			const shown = values[field];
			const growth = shown ?? (p.proposed ? p.growth : null);
			if (growth == null) return [];
			const from = num(p.from.value);
			const years = p.to.year - p.from.year;
			if (!(from > 0) || years <= 0) return [];
			const end = clamp(valueAt(from, years, Number(growth)));
			const lo = growthAt(from, years, domain.lo);
			const hi = growthAt(from, years, domain.hi);
			return [{
				field,
				key,
				growth,
				proposed: shown == null,
				from,
				years,
				path: polyline([
					[x(p.from.year), y(from)],
					[x(p.to.year), y(end)]
				]),
				hx: x(p.to.year),
				hy: y(end),
				min: Math.ceil(lo * 10) / 10,
				max: Math.floor(hi * 10) / 10
			}];
		})
	);

	const fan = $derived.by(() => {
		const p = chart.eps;
		if (!p || !domain) return [];
		const from = num(p.from.value);
		const years = p.to.year - p.from.year;
		if (!(from > 0) || years <= 0) return [];
		return FAN.map((g) => ({
			g,
			path: polyline([
				[x(p.from.year), y(from)],
				[x(p.to.year), y(valueAt(from, years, g))]
			]),
			lx: x(p.to.year) + 4,
			ly: y(valueAt(from, years, g)),
			/** Every other guide is labelled, inside the chart only. */
			labelled:
				g % 10 === 0 && y(valueAt(from, years, g)) >= top && y(valueAt(from, years, g)) <= bottom
		}));
	});

	function growthLabel(value: string): string {
		return t('chart-value-growth', { value: amount(value) });
	}

	function projectionText(key: 'sales' | 'eps'): string | null {
		const p = chart[key];
		if (!p) return null;
		return t(p.proposed ? 'chart-projection-proposed' : 'chart-projection', {
			figure: key === 'sales' ? t('study-kind-sales') : t('study-kind-eps'),
			from: amount(p.from.value),
			first: String(p.from.year),
			to: amount(p.to.value),
			last: String(p.to.year),
			growth: amount(p.growth)
		});
	}
</script>

<figure class="mt-4">
	<figcaption id="growth-chart-title" class="font-semibold">{t('chart-growth-title')}</figcaption>
	<p class="text-muted">{t('chart-growth-hint')}</p>
	{#if !domain || chart.series.length === 0}
		<p class="mt-2">{t('chart-nothing')}</p>
	{:else}
		<svg
			viewBox="0 0 {W} {H}"
			class="mt-2 w-full max-w-3xl select-none"
			role="group"
			aria-labelledby="growth-chart-title"
		>
			<defs>
				<clipPath id="growth-plot">
					<rect x={left} y={top} width={right - left} height={bottom - top} />
				</clipPath>
			</defs>
			<g aria-hidden="true" class="axis">
				{#each logTicks(domain) as tick (tick)}
					<line x1={left} x2={right} y1={y(tick)} y2={y(tick)} class="grid" />
					<text x={left - 6} y={y(tick) + 4} text-anchor="end">{amount(String(tick))}</text>
				{/each}
				{#each Array.from({ length: last - first + 1 }, (_, i) => first + i) as year (year)}
					<text x={x(year)} y={bottom + 18} text-anchor="middle">{String(year).slice(2)}</text>
				{/each}
				<line x1={left} x2={right} y1={bottom} y2={bottom} class="base" />
			</g>
			<g clip-path="url(#growth-plot)">
				<g aria-hidden="true">
					{#each fan as guide (guide.g)}
						<path d={guide.path} class="fan" />
					{/each}
					<!-- The price range of each year: a bar from the low to the high. -->
					{#each chart.series as s (s.year)}
						{#if num(s.high_price) > 0 && num(s.low_price) > 0}
							<line
								x1={x(s.year)}
								x2={x(s.year)}
								y1={y(num(s.low_price))}
								y2={y(num(s.high_price))}
								class="price"
							/>
						{/if}
					{/each}
					<path d={path('sales')} class="history" />
					{#each history('sales') as [px, py, typed] (px)}
						{#if typed}
							<rect x={px - 3.5} y={py - 3.5} width="7" height="7" class="typed" data-typed-point="sales" />
						{:else}
							<rect x={px - 3} y={py - 3} width="6" height="6" class="mark" />
						{/if}
					{/each}
					<path d={path('eps')} class="history eps" />
					{#each history('eps') as [px, py, typed] (px)}
						{#if typed}
							<circle cx={px} cy={py} r="4" class="typed" data-typed-point="eps" />
						{:else}
							<circle cx={px} cy={py} r="3.5" class="mark" />
						{/if}
					{/each}
					{#each chart.series as s (s.year)}
						{#each ['high_price', 'low_price'] as const as end (end)}
							{#if s.typed.includes(end) && num(s[end]) > 0}
								<rect
									x={x(s.year) - 2.5}
									y={y(num(s[end])) - 5}
									width="5"
									height="10"
									class="typed"
									data-typed-point={end}
								/>
							{/if}
						{/each}
					{/each}
				</g>
				{#each projections as p (p.field)}
						<LineHandle
							path={p.path}
							x={p.hx}
							y={p.hy}
							value={p.growth}
							set={!p.proposed}
							label={t('chart-line-of', { judgment: names[p.field] })}
							valueText={p.proposed
								? `${t('chart-proposed')} ${growthLabel(p.growth)}`
								: growthLabel(p.growth)}
							min={p.min}
							max={p.max}
							{editing}
							dash={p.proposed ? '2 4' : '7 5'}
							width={p.key === 'eps' ? 2.5 : 2}
							at={(py) =>
								snap(growthAt(p.from, p.years, clamp(scale.invert(domain!, py, bottom, top))))}
							onmove={(value) => onmove(p.field, value)}
							onsettle={(value) => onsettle(p.field, value)}
							{onabandon}
						/>
				{/each}
			</g>
			<g aria-hidden="true" class="labels">
				{#each fan as guide (guide.g)}
					{#if guide.labelled}
						<text x={guide.lx} y={guide.ly + 3} class="fan-label">{guide.g} %</text>
					{/if}
				{/each}
				{#each projections as p (p.field)}
					<!-- Above the end of the line, inside the chart. -->
					<text x={p.hx - 8} y={p.hy - 10} text-anchor="end">
						{p.key === 'sales' ? t('chart-sales') : t('chart-eps')}{p.proposed
							? ` · ${t('chart-proposed')}`
							: ''}
					</text>
				{/each}
				{#if history('sales').length > 0}
					{@const [px, py] = history('sales')[0]!}
					<text x={px + 6} y={py - 8}>{t('chart-sales')}</text>
				{/if}
				{#if history('eps').length > 0}
					{@const [px, py] = history('eps')[0]!}
					<text x={px + 6} y={py + 16}>{t('chart-eps')}</text>
				{/if}
			</g>
		</svg>
		<p class="text-sm text-muted" aria-hidden="true">
			<span class="mr-3">▪ {t('chart-sales')}</span>
			<span class="mr-3">● {t('chart-eps')}</span>
			<span class="mr-3">┃ {t('chart-price')}</span>
			<span class="mr-3">┅ {t('chart-proposed')}</span>
			{#if anyTyped}<span class="mr-3" data-typed-legend>□ ○ ▯ {t('chart-typed-legend')}</span>{/if}
		</p>
	{/if}
	<!-- E03-REQ-89 — the same values for screen readers. -->
	<table class="sr-only">
		<caption>{t('chart-table', { chart: t('chart-growth-title') })}</caption>
		<thead>
			<tr>
				<th scope="col">{t('chart-year')}</th>
				<th scope="col">{t('study-kind-sales')}</th>
				<th scope="col">{t('study-kind-eps')}</th>
				<th scope="col">{t('study-kind-high-price')}</th>
				<th scope="col">{t('study-kind-low-price')}</th>
			</tr>
		</thead>
		<tbody>
			{#each chart.series as s (s.year)}
				<tr>
					<th scope="row">{s.year}</th>
					{#each ['sales', 'eps', 'high_price', 'low_price'] as const as key (key)}
						<td
							>{s[key] == null ? t('study-none') : amount(s[key])}{#if s.typed.includes(key)}
								({t('chart-typed')}){/if}</td
						>
					{/each}
				</tr>
			{/each}
			{#each ['sales', 'eps'] as const as key (key)}
				{@const text = projectionText(key)}
				{#if text}
					<tr><td colspan="5">{text}</td></tr>
				{/if}
			{/each}
		</tbody>
	</table>
</figure>

<style>
	.axis text,
	.labels text {
		font-size: 11px;
		fill: var(--color-muted);
	}
	.labels text {
		fill: var(--color-ink);
	}
	.labels .fan-label {
		fill: var(--color-muted);
		font-size: 9px;
	}
	.grid {
		stroke: var(--color-line);
		stroke-width: 0.6;
	}
	.base {
		stroke: var(--color-field);
	}
	.fan {
		fill: none;
		stroke: var(--color-line);
		stroke-width: 0.8;
	}
	.price {
		stroke: var(--color-field);
		stroke-width: 3;
		stroke-linecap: round;
	}
	.history {
		fill: none;
		stroke: var(--color-muted);
		stroke-width: 1.5;
	}
	.history.eps {
		stroke-width: 2;
	}
	.mark {
		fill: var(--color-muted);
	}
	.typed {
		fill: white;
		stroke: var(--color-ink);
		stroke-width: 1.5;
	}
</style>
