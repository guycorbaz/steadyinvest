<!-- E03-REQ-85 to 89 — the high and low P/E of each year (section 3, columns D and E), their
     averages, and the judged high and low P/E as lines that the lock holder drags or moves with
     the arrow keys. A line not set yet starts from the average, drawn hollow and "not set": it is
     stored only once the member moves it. A table gives the same values to screen readers. -->
<script lang="ts">
	import type { Figures, LineJudgment } from '#lib/commands.ts';
	import { linearDomain, linearTicks, scale, snap, STEP } from '#lib/chart.ts';
	import Terms from '#lib/Terms.svelte';
	import { amount, t } from '#lib/text.svelte.ts';
	import LineHandle from './LineHandle.svelte';

	type Pe = 'judged_avg_high_pe' | 'judged_avg_low_pe';
	type Props = {
		/** Section 3 as shown: the stored study, or a preview while a line moves. */
		s3: Figures['s3'];
		/** The figures of the stored study and its judged lines: the scale stays still while a
		 * line moves. */
		frame: { s3: Figures['s3']; values: Record<Pe, string | null> };
		values: Record<Pe, string | null>;
		editing: boolean;
		names: Record<Pe, string>;
		onmove: (field: LineJudgment, value: string) => void;
		onsettle: (field: LineJudgment, value: string) => void;
		onabandon?: () => void;
	};
	let { s3, frame, values, editing, names, onmove, onsettle, onabandon }: Props = $props();

	const W = 640;
	const H = 260;
	const left = 44;
	const right = W - 96;
	const top = 12;
	const bottom = H - 28;
	const num = (v: string | null | undefined) => (v == null ? NaN : Number(v));

	const domain = $derived(
		linearDomain([
			...frame.s3.rows.flatMap((r) => [num(r.d), num(r.e)]),
			num(frame.s3.avg_d),
			num(frame.s3.avg_e),
			num(frame.values.judged_avg_high_pe),
			num(frame.values.judged_avg_low_pe)
		])
	);
	const years = $derived(s3.rows.map((r) => r.year));
	const first = $derived(years[0] ?? 0);
	const last = $derived(years.at(-1) ?? first);
	const x = (year: number) =>
		left + ((year - first + 0.5) / (last - first + 1)) * (right - left);
	const y = (value: number) => (domain ? scale(domain, value, bottom, top) : bottom);

	function polyline(points: [number, number][]): string {
		return points.map(([px, py], i) => `${i === 0 ? 'M' : 'L'}${px.toFixed(1)},${py.toFixed(1)}`).join(' ');
	}
	const points = (column: 'd' | 'e'): [number, number][] =>
		s3.rows.filter((r) => num(r[column]) > 0).map((r) => [x(r.year), y(num(r[column]))]);

	const lines = $derived(
		(
			[
				{ field: 'judged_avg_high_pe', average: s3.avg_d, name: t('chart-high-pe') },
				{ field: 'judged_avg_low_pe', average: s3.avg_e, name: t('chart-low-pe') }
			] as const
		).flatMap(({ field, average, name }) => {
			const value = values[field] ?? average;
			if (value == null || !domain) return [];
			const at = y(Math.min(domain.hi, Math.max(domain.lo, Number(value))));
			return [
				{
					field,
					name,
					value,
					set: values[field] != null,
					y: at,
					path: polyline([
						[left, at],
						[right, at]
					])
				}
			];
		})
	);
</script>

<figure class="mt-4">
	<figcaption id="pe-chart-title" class="font-semibold">{t('chart-pe-title')}</figcaption>
	{#if !domain || s3.rows.length === 0}
		<p class="mt-2">{t('chart-nothing')}</p>
	{:else}
		<svg
			viewBox="0 0 {W} {H}"
			class="mt-2 w-full max-w-3xl select-none"
			role="group"
			aria-labelledby="pe-chart-title"
		>
			<g aria-hidden="true" class="axis">
				{#each linearTicks(domain) as tick (tick)}
					<line x1={left} x2={right} y1={y(tick)} y2={y(tick)} class="grid" />
					<text x={left - 6} y={y(tick) + 4} text-anchor="end">{amount(String(tick))}</text>
				{/each}
				{#each years as year (year)}
					<text x={x(year)} y={bottom + 18} text-anchor="middle">{String(year).slice(2)}</text>
				{/each}
			</g>
			<g aria-hidden="true">
				{#each [{ value: s3.avg_d, key: 'd' }, { value: s3.avg_e, key: 'e' }] as average (average.key)}
					{#if num(average.value) > 0}
						<line
							x1={left}
							x2={right}
							y1={y(num(average.value))}
							y2={y(num(average.value))}
							class="average"
						/>
					{/if}
				{/each}
				<path d={polyline(points('d'))} class="history" />
				{#each points('d') as [px, py] (px)}
					<path d="M{px},{py - 4} L{px + 4},{py + 3} L{px - 4},{py + 3} Z" class="mark" />
				{/each}
				<path d={polyline(points('e'))} class="history" />
				{#each points('e') as [px, py] (px)}
					<path d="M{px},{py + 4} L{px + 4},{py - 3} L{px - 4},{py - 3} Z" class="mark" />
				{/each}
			</g>
			{#each lines as line (line.field)}
				<LineHandle
					path={line.path}
					x={right}
					y={line.y}
					value={line.value}
					set={line.set}
					label={t('chart-line-of', { judgment: names[line.field] })}
					valueText={line.set
						? amount(line.value)
						: t('chart-value-unset', { value: amount(line.value) })}
					min={STEP}
					max={domain.hi}
					{editing}
					dash={line.set ? undefined : '1 5'}
					width={line.set ? 2.5 : 1.5}
					at={(py) =>
						snap(Math.min(domain!.hi, Math.max(STEP, scale.invert(domain!, py, bottom, top))))}
					onmove={(value) => onmove(line.field, value)}
					onsettle={(value) => onsettle(line.field, value)}
					{onabandon}
				/>
			{/each}
			<g aria-hidden="true" class="labels">
				{#each lines as line (line.field)}
					<text x={right + 12} y={line.y + 4}>
						{line.name}
						{line.set ? amount(line.value) : t('chart-not-set')}
					</text>
				{/each}
			</g>
		</svg>
		<p class="text-sm text-muted" aria-hidden="true">
			<span class="mr-3">▲ <Terms text={t('chart-high-pe')} speak={false} /></span>
			<span class="mr-3">▼ <Terms text={t('chart-low-pe')} speak={false} /></span>
			<span class="mr-3">┄ {t('chart-average')}</span>
		</p>
	{/if}
	<!-- In a hidden box: a caption of a table hidden by itself still shows on screen (E03-REQ-152). -->
	<div class="sr-only">
		<table>
			<caption>{t('chart-table', { chart: t('chart-pe-title') })}</caption>
			<thead>
				<tr>
					<th scope="col">{t('chart-year')}</th>
					<th scope="col"><Terms text={t('chart-high-pe')} speak={false} /></th>
					<th scope="col"><Terms text={t('chart-low-pe')} speak={false} /></th>
				</tr>
			</thead>
			<tbody>
				{#each s3.rows as row (row.year)}
					<tr>
						<th scope="row">{row.year}</th>
						<td>{row.d == null ? t('study-none') : amount(row.d)}</td>
						<td>{row.e == null ? t('study-none') : amount(row.e)}</td>
					</tr>
				{/each}
				<tr>
					<th scope="row">{t('chart-average')}</th>
					<td>{s3.avg_d == null ? t('study-none') : amount(s3.avg_d)}</td>
					<td>{s3.avg_e == null ? t('study-none') : amount(s3.avg_e)}</td>
				</tr>
				{#each ['judged_avg_high_pe', 'judged_avg_low_pe'] as const as field (field)}
					<tr>
						<td colspan="3">
							{t('chart-judged', {
								judgment: names[field],
								value: values[field] == null ? t('chart-not-set') : amount(values[field]!)
							})}
						</td>
					</tr>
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
	.grid {
		stroke: var(--color-line);
		stroke-width: 0.6;
	}
	.average {
		stroke: var(--color-field);
		stroke-width: 1;
		stroke-dasharray: 4 3;
	}
	.history {
		fill: none;
		stroke: var(--color-muted);
		stroke-width: 1.5;
	}
	.mark {
		fill: var(--color-muted);
	}
</style>
