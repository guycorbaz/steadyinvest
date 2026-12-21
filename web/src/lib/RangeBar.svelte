<!-- Story 3.13 (E03-REQ-186, owner decision of 2026-12-21) — where the latest price stands in the
     forecast range of the latest validation: a small bar cut into the three NAIC zones (25 / 50 /
     25 % of the range), a marker at the price, and the position in words beside it. Never by colour
     alone: the words say the percentage and the zone, or that the price is above the forecast high
     price (marker held at the right end) or below the forecast low price (marker at the left end
     with an arrow outside the bar). `compact`, beside a zone already written: the percentage alone,
     or that the price is below the forecast low price; the name keeps every word. One image for a screen reader, named by the same words. The
     server gives the percentage (AD-10); this component only places the marker. -->
<script lang="ts">
	import type { Position } from './commands.ts';
	import { markerAt, sideOf } from './studies.ts';
	import { amount, t } from './text.svelte.ts';
	import { positionText } from './verdict.ts';

	type Props = {
		/** Percent of the range from its low; `null`: no range, or no price. */
		range: string | null;
		position: Position;
		provisional: boolean;
		compact?: boolean;
	};
	let { range, position, provisional, compact = false }: Props = $props();

	const side = $derived(sideOf(position));
	const below = $derived(side === 'below');
	const above = $derived(side === 'above');
	const words = $derived.by(() => {
		if (range === null) return t('study-none');
		let text: string;
		if (below) text = t('range-below');
		else if (above) text = t('range-above');
		else if (position === 'buy' || position === 'hold' || position === 'sell')
			text = t('range-in-zone', { pct: amount(range), zone: positionText(position) });
		else text = t('range-in', { pct: amount(range) });
		return provisional ? t('range-provisional', { text }) : text;
	});
	const shown = $derived(
		!compact || range === null ? words : below ? t('range-below') : `${amount(range)}\u00a0%`
	);
</script>

{#if range === null}
	<span data-range="none">{words}</span>
{:else}
	<span
		class="range"
		class:compact
		role="img"
		aria-label={words}
		data-range={side}
	>
		<span class="arrow" aria-hidden="true"
			>{#if below}<svg viewBox="0 0 8 10" width="8" height="10" data-arrow><path d="M8 0v10L0 5z" /></svg
				>{/if}</span
		>
		<span class="bar" aria-hidden="true">
			<span class="zone buy"></span><span class="zone hold"></span><span class="zone sell"></span>
			<span class="marker" class:outside={below || above} style:left="{markerAt(range)}%" data-marker
			></span>
		</span>
		<span class="words" aria-hidden="true">{shown}</span>
	</span>
{/if}

<style>
	.range {
		display: inline-flex;
		align-items: center;
		gap: 0.375rem;
		white-space: nowrap;
	}
	.arrow {
		display: inline-flex;
		flex: none;
		width: 0.5rem;
		fill: var(--color-ink);
	}
	.bar {
		position: relative;
		display: inline-flex;
		flex: none;
		width: 4.5rem;
		height: 0.625rem;
		border: 1px solid var(--color-ink);
		border-radius: 2px;
	}
	.zone {
		height: 100%;
	}
	/* The zones of the NAIC Handbook: 25 / 50 / 25 % of the range, with a dark edge between them. */
	.zone.buy {
		width: 25%;
		background: color-mix(in srgb, var(--color-zone-buy) 35%, white);
		border-right: 1px solid var(--color-ink);
	}
	.zone.hold {
		width: 50%;
		background: color-mix(in srgb, var(--color-zone-hold) 35%, white);
		border-right: 1px solid var(--color-ink);
	}
	.zone.sell {
		width: 25%;
		background: color-mix(in srgb, var(--color-zone-sell) 35%, white);
	}
	.marker {
		position: absolute;
		top: -4px;
		bottom: -4px;
		width: 3px;
		margin-left: -1.5px;
		background: var(--color-ink);
		border-radius: 1px;
	}
	/* Outside the range: a marker held at the end, hollow, so that it reads apart from one inside. */
	.marker.outside {
		width: 5px;
		margin-left: -2.5px;
		background: white;
		border: 2px solid var(--color-ink);
	}
	/* In a column: the longer words wrap, the bar keeps its width. */
	.range.compact {
		white-space: normal;
	}
	/* « Below the forecast low price » on two lines or so, never a word a line. */
	.range.compact[data-range='below'] .words {
		min-width: 5rem;
	}
	.words {
		font-size: 0.875rem;
	}
</style>
