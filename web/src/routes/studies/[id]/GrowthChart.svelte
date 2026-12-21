<!-- E03-REQ-83 to 89 — the chart of section 1, as on the NAIC form: sales, earnings per share and
     the yearly price range on a semi-log scale, where equal slopes are equal growth. Each growth
     runs dashed from the latest point of its line to the horizon; while it is not judged it is
     dotted, as the legend says, and its slider says "Proposed" (AD-6). The lock holder drags the growth lines or moves them
     with the arrow keys. Only zones carry colour: lines differ by weight, dash and marks
     (screens, section 1). A table gives the same values to screen readers.
     Story 3.11 — sales in millions; each axis fitted to what it draws on 1-2-5 ticks whose labels
     never collide; one axis, or sales left and the per-share values right with the same height
     for a decade; no series named inside the plot: the legend and the axis titles name them. -->
<script lang="ts">
	import type { Chart, ChartAxes, LineJudgment } from '#lib/commands.ts';
	import {
		fittedDomain,
		growthAt,
		runs,
		sameDecades,
		scale,
		snap,
		spaced,
		ticks125,
		valueAt,
		yearStride,
		type Domain
	} from '#lib/chart.ts';
	import { expansions } from '#lib/glossary.ts';
	import Help from '#lib/Help.svelte';
	import Terms from '#lib/Terms.svelte';
	import { amount, shownAbbreviations, t } from '#lib/text.svelte.ts';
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
		/** One semi-log axis, or sales left and the per-share values right (E03-REQ-147). */
		axes: ChartAxes;
		/** Saves the choice: the reason when it is refused, else `null`. */
		onaxes: (axes: ChartAxes) => Promise<string | null>;
		onmove: (field: LineJudgment, value: string) => void;
		onsettle: (field: LineJudgment, value: string) => void;
		onabandon?: () => void;
	};
	let { chart, frame, values, editing, names, axes, onaxes, onmove, onsettle, onabandon }: Props =
		$props();

	const separate = $derived(axes === 'separate');
	const W = 600;
	const H = 360;
	const left = 60;
	// Separate axes: the per-share labels on the right, then the rates of the guides.
	const right = $derived(W - (separate ? 92 : 36));
	const top = 26;
	const bottom = H - 28;
	const FAN = [5, 10, 15, 20, 25, 30];
	/** The size of the tick labels and of the rates of the guides, as the styles below give them;
	 * a text's box is about 1.4 times its size, so two labels closer than that would touch
	 * (E03-REQ-146, 151). */
	const LABEL = 11;
	const RATE = 9;
	const GAP = Math.ceil(LABEL * 1.4) + 1;
	const RATE_GAP = Math.ceil(RATE * 1.4) + 1;
	const axesId = $props.id();
	let axesBox = $state<HTMLFieldSetElement | null>(null);
	/** Why the last choice of axes was not saved; the radios then show the saved one again. */
	let axesRefused = $state<string | null>(null);
	async function chooseAxes(chosen: ChartAxes) {
		axesRefused = await onaxes(chosen);
		if (axesRefused === null) return;
		for (const radio of axesBox?.querySelectorAll('input') ?? []) radio.checked = radio.value === axes;
	}

	const num = (v: string | null | undefined) => (v == null ? NaN : Number(v));
	const lines = [
		{ field: 'projected_sales_growth_pct', key: 'sales' },
		{ field: 'projected_eps_growth_pct', key: 'eps' }
	] as const;

	/** Where the 30 % guide ends: the fan is drawn, so the axis holds it (E03-REQ-145). */
	function fanEnds(c: Chart): number[] {
		const p = c.eps;
		if (!p) return [];
		const from = num(p.from.value);
		const years = p.to.year - p.from.year;
		return from > 0 && years > 0 ? [valueAt(from, years, FAN[0]!), valueAt(from, years, FAN.at(-1)!)] : [];
	}

	/** E03-REQ-145, 148 — each axis fitted to what it draws, from the stored study so that the
	 * scale stays still while a line moves; with separate axes both give a decade one height. */
	const domains = $derived.by((): { sales: Domain | null; share: Domain | null } => {
		const sales: number[] = [];
		const share: number[] = [];
		for (const y of frame.series) {
			sales.push(num(y.sales));
			share.push(num(y.eps), num(y.high_price), num(y.low_price));
		}
		if (frame.sales) sales.push(num(frame.sales.from.value), num(frame.sales.to.value));
		if (frame.eps) share.push(num(frame.eps.from.value), num(frame.eps.to.value));
		share.push(...fanEnds(frame));
		if (!separate) {
			const one = fittedDomain([...sales, ...share]);
			return { sales: one, share: one };
		}
		const a = fittedDomain(sales);
		const b = fittedDomain(share);
		if (a && b) {
			const [sa, sb] = sameDecades(a, b);
			return { sales: sa, share: sb };
		}
		return { sales: a, share: b };
	});
	const domainOf = (key: 'sales' | 'eps') => (key === 'sales' ? domains.sales : domains.share);
	const drawable = $derived(domains.sales !== null || domains.share !== null);

	const first = $derived(chart.series[0]?.year ?? 0);
	const last = $derived(chart.horizon ?? chart.series.at(-1)?.year ?? first);
	const x = (year: number) =>
		left + ((year - first + 0.5) / (last - first + 1)) * (right - left);
	const yOn = (domain: Domain | null, value: number) =>
		domain ? scale(domain, value, bottom, top) : bottom;
	const ySales = (value: number) => yOn(domains.sales, value);
	const yShare = (value: number) => yOn(domains.share, value);
	const yOf = (key: 'sales' | 'eps') => (key === 'sales' ? ySales : yShare);
	/** Inside the scale: a dragged end never leaves the chart. */
	const clampOn = (domain: Domain | null, value: number) =>
		domain ? Math.min(domain.hi, Math.max(domain.lo, value)) : value;

	/** The ticks of an axis, each with its height and whether its label is kept (E03-REQ-146). */
	function ticksOf(domain: Domain | null) {
		if (!domain) return [];
		const ticks = ticks125(domain).map((v) => ({ v, y: scale(domain, v, bottom, top) }));
		const kept = spaced(
			ticks.map((tick) => tick.y),
			GAP
		);
		return ticks.map((tick, i) => ({ ...tick, labelled: kept[i]! }));
	}
	/** The grid and the left labels: the one axis, or the sales axis. */
	const leftTicks = $derived(ticksOf(domains.sales ?? domains.share));
	/** Separate axes: the per-share axis on the right, which also draws the grid. */
	const rightTicks = $derived(separate ? ticksOf(domains.share) : []);
	const gridTicks = $derived(separate && domains.share ? rightTicks : leftTicks);

	/** E03-REQ-150 — a two-digit year label every `stride` years, never two overlapping. */
	const stride = $derived(yearStride((right - left) / Math.max(1, last - first + 1), 18));
	const years = $derived(
		Array.from({ length: last - first + 1 }, (_, i) => first + i).filter(
			(_, i) => i % stride === 0
		)
	);

	function polyline(points: [number, number][]): string {
		return points.map(([px, py], i) => `${i === 0 ? 'M' : 'L'}${px.toFixed(1)},${py.toFixed(1)}`).join(' ');
	}

	type Point = Chart['series'][number];
	/** The points of a series: x, y, and whether the figure was typed by hand (E03-REQ-139). */
	function history(key: 'sales' | 'eps'): [number, number, boolean][] {
		const y = yOf(key);
		return chart.series
			.filter((s) => num(s[key]) > 0)
			.map((s) => [x(s.year), y(num(s[key])), s.typed.includes(key)]);
	}

	/** The line of a series, broken at each year without a value (E03-REQ-125). */
	function path(key: 'sales' | 'eps'): string {
		const y = yOf(key);
		return runs(chart.series, (s: Point) => num(s[key]) > 0)
			.map((run) => polyline(run.map((s) => [x(s.year), y(num(s[key]))])))
			.join(' ');
	}

	// A point typed by hand: the hollow shape of its own series (E03-REQ-139, review of PR #337),
	// a square for the sales, a circle for the EPS, a narrow bar for an end of the price range.
	const anyTyped = $derived(chart.series.some((s) => s.typed.length > 0));

	/** A projection as drawn, on the axis of its series (E03-REQ-149): its start, the growth
	 * shown, and where that growth leads. */
	const projections = $derived(
		lines.flatMap(({ field, key }) => {
			const p = chart[key];
			const domain = domainOf(key);
			if (!p || !domain) return [];
			const y = yOf(key);
			const shown = values[field];
			const growth = shown ?? (p.proposed ? p.growth : null);
			if (growth == null) return [];
			const from = num(p.from.value);
			const years = p.to.year - p.from.year;
			if (!(from > 0) || years <= 0) return [];
			const end = clampOn(domain, valueAt(from, years, Number(growth)));
			const lo = growthAt(from, years, domain.lo);
			const hi = growthAt(from, years, domain.hi);
			return [{
				field,
				key,
				domain,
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

	/** The 5–30 % guides, on the per-share axis (E03-REQ-149); their rates stand right of the
	 * plot, every other one, never two too close. */
	const fan = $derived.by(() => {
		const p = chart.eps;
		if (!p || !domains.share) return [];
		const from = num(p.from.value);
		const years = p.to.year - p.from.year;
		if (!(from > 0) || years <= 0) return [];
		const guides = FAN.map((g) => {
			const ly = yShare(valueAt(from, years, g));
			return {
				g,
				path: polyline([
					[x(p.from.year), yShare(from)],
					[x(p.to.year), ly]
				]),
				ly,
				labelled: g % 10 === 0 && ly >= top && ly <= bottom
			};
		});
		const shown = guides.filter((guide) => guide.labelled);
		const kept = spaced(
			shown.map((guide) => guide.ly),
			RATE_GAP
		);
		shown.forEach((guide, i) => (guide.labelled = kept[i]!));
		return guides;
	});
	const fanX = $derived(separate ? right + 52 : right + 4);

	function growthLabel(value: string): string {
		return t('chart-value-growth', { value: amount(value) });
	}

	function projectionText(key: 'sales' | 'eps'): string | null {
		const p = chart[key];
		if (!p) return null;
		return t(p.proposed ? 'chart-projection-proposed' : 'chart-projection', {
			figure: key === 'sales' ? t('chart-sales-millions') : t('study-kind-eps'),
			from: amount(p.from.value),
			first: String(p.from.year),
			to: amount(p.to.value),
			last: String(p.to.year),
			growth: amount(p.growth)
		});
	}
</script>

<figure class="mt-4 flex flex-col gap-2" data-growth-chart>
	<figcaption id="growth-chart-title" class="font-semibold">{t('chart-growth-title')}</figcaption>
	<p class="text-muted" data-chart-hint>
		{t(separate ? 'chart-growth-hint-separate' : 'chart-growth-hint-one')}
	</p>
	<!-- E03-REQ-147 — one axis or separate axes, saved for the member; a reader chooses too. -->
	<fieldset bind:this={axesBox} class="flex flex-wrap items-center gap-x-4 gap-y-1" data-chart-axes>
		<legend class="float-left mr-2 flex items-center font-medium">
			{t('chart-axes')}<Help label={t('chart-axes')} key="help-chart-axes" />
		</legend>
		{#each [['one', 'chart-axes-one'], ['separate', 'chart-axes-separate']] as const as [value, key] (value)}
			<label class="flex min-h-6 items-center gap-2">
				<input
					class="size-4"
					type="radio"
					name="{axesId}-axes"
					{value}
					checked={axes === value}
					onchange={() => chooseAxes(value)}
				/>
				{t(key)}
			</label>
		{/each}
		{#if axesRefused}
			<p class="text-sm text-error" role="alert" data-axes-refused>
				{t('chart-axes-refused', { reason: axesRefused })}
			</p>
		{/if}
	</fieldset>
	{#if !drawable || chart.series.length === 0}
		<p>{t('chart-nothing')}</p>
	{:else}
		<svg
			viewBox="0 0 {W} {H}"
			class="w-full max-w-3xl select-none"
			role="group"
			aria-labelledby="growth-chart-title"
			data-axes={axes}
		>
			<defs>
				<clipPath id="growth-plot">
					<rect x={left} y={top} width={right - left} height={bottom - top} />
				</clipPath>
			</defs>
			<g aria-hidden="true" class="axis">
				<!-- The axis titles, above the plot, where no curve runs (E03-REQ-144, 151). An SVG text
				     holds no <abbr>: the title of its group gives the full forms on hover (E03-REQ-163);
				     a screen reader reads the chart's table instead. -->
				{#if separate}
					<g data-axis-hover
						><title>{expansions(t('chart-axis-sales'), shownAbbreviations())}</title><text
							x={4}
							y={12}
							class="title"
							data-axis-title="sales">{t('chart-axis-sales')}</text
						></g
					>
					<g data-axis-hover
						><title>{expansions(t('chart-axis-per-share'), shownAbbreviations())}</title><text
							x={W - 4}
							y={12}
							text-anchor="end"
							class="title"
							data-axis-title="share">{t('chart-axis-per-share')}</text
						></g
					>
				{:else}
					<g data-axis-hover
						><title>{expansions(t('chart-axis-one'), shownAbbreviations())}</title><text
							x={4}
							y={12}
							class="title"
							data-axis-title="one">{t('chart-axis-one')}</text
						></g
					>
				{/if}
				{#each gridTicks as tick (tick.v)}
					<line x1={left} x2={right} y1={tick.y} y2={tick.y} class={tick.labelled ? 'grid' : 'grid minor'} />
				{/each}
				{#each leftTicks as tick (tick.v)}
					{#if separate}
						<line x1={left - 4} x2={left} y1={tick.y} y2={tick.y} class="base" />
					{/if}
					{#if tick.labelled}
						<text x={left - 6} y={tick.y + 4} text-anchor="end" data-tick="left">{amount(String(tick.v))}</text>
					{/if}
				{/each}
				{#each rightTicks as tick (tick.v)}
					{#if tick.labelled}
						<text x={right + 6} y={tick.y + 4} data-tick="right">{amount(String(tick.v))}</text>
					{/if}
				{/each}
				{#each years as year (year)}
					<text x={x(year)} y={bottom + 18} text-anchor="middle" data-year-label>{String(year).slice(2)}</text>
				{/each}
				<line x1={left} x2={right} y1={bottom} y2={bottom} class="base" />
				{#if separate}
					<line x1={left} x2={left} y1={top} y2={bottom} class="base" />
					<line x1={right} x2={right} y1={top} y2={bottom} class="base" />
				{/if}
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
								y1={yShare(num(s.low_price))}
								y2={yShare(num(s.high_price))}
								class="price"
								data-price-bar
							/>
						{/if}
					{/each}
					<path d={path('sales')} class="history" data-series="sales" />
					{#each history('sales') as [px, py, typed] (px)}
						{#if typed}
							<rect x={px - 3.5} y={py - 3.5} width="7" height="7" class="typed" data-typed-point="sales" />
						{:else}
							<rect x={px - 3} y={py - 3} width="6" height="6" class="mark" data-point="sales" />
						{/if}
					{/each}
					<path d={path('eps')} class="history eps" data-series="eps" />
					{#each history('eps') as [px, py, typed] (px)}
						{#if typed}
							<circle cx={px} cy={py} r="4" class="typed" data-typed-point="eps" />
						{:else}
							<circle cx={px} cy={py} r="3.5" class="mark" data-point="eps" />
						{/if}
					{/each}
					{#each chart.series as s (s.year)}
						{#each ['high_price', 'low_price'] as const as end (end)}
							{#if s.typed.includes(end) && num(s[end]) > 0}
								<rect
									x={x(s.year) - 2.5}
									y={yShare(num(s[end])) - 5}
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
							snap(growthAt(p.from, p.years, clampOn(p.domain, scale.invert(p.domain, py, bottom, top))))}
						onmove={(value) => onmove(p.field, value)}
						onsettle={(value) => onsettle(p.field, value)}
						{onabandon}
					/>
				{/each}
			</g>
			<!-- The rates of the guides, right of the plot: no series is named inside it, so that
			     no label lies over a curve (E03-REQ-151). -->
			<g aria-hidden="true" class="labels">
				{#each fan as guide (guide.g)}
					{#if guide.labelled}
						<text x={fanX} y={guide.ly + 3} class="fan-label" data-fan-label>{guide.g} %</text>
					{/if}
				{/each}
			</g>
		</svg>
		<p class="flex flex-wrap gap-x-4 gap-y-1 text-sm text-muted" aria-hidden="true" data-chart-legend>
			<span>▪ {t('chart-sales-millions')}</span>
			<span>● <Terms text={t('chart-eps')} /></span>
			<span>┃ {t('chart-price')}</span>
			<span>╌ {t('chart-growth-line')}</span>
			<span>┅ {t('chart-proposed')}</span>
			{#if anyTyped}<span data-typed-legend>□ ○ ▯ {t('chart-typed-legend')}</span>{/if}
		</p>
	{/if}
	<!-- E03-REQ-89 — the same values for screen readers. The table sits in a hidden box: a caption
	     of a table hidden by itself still shows on screen (E03-REQ-152). -->
	<div class="sr-only">
		<table>
			<caption>{t('chart-table', { chart: t('chart-growth-title') })}</caption>
			<thead>
				<tr>
					<th scope="col">{t('chart-year')}</th>
					<th scope="col">{t('chart-sales-millions')}</th>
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
	</div>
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
	.axis .title {
		fill: var(--color-ink);
		font-weight: 600;
	}
	.grid {
		stroke: var(--color-line);
		stroke-width: 0.8;
	}
	.grid.minor {
		stroke-width: 0.4;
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
