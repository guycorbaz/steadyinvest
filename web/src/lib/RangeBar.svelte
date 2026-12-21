<!-- Story 3.13 (E03-REQ-186, owner decision of 2026-12-21) — where the latest price stands in the
     forecast range of the latest validation: a small bar cut into the three NAIC zones (25 / 50 /
     25 % of the range), a marker at the price, and the position in words beside it. Never by colour
     alone: the words say the percentage and the zone, or that the price is above the forecast high
     price (marker held at the right end) or below the forecast low price (marker at the left end
     with an arrow outside the bar). One image for a screen reader, named by the same words. The
     server gives the percentage (AD-10); this component only places the marker. -->
<script lang="ts">
	import type { Position } from './commands.ts';
	import { markerAt } from './studies.ts';
	import { amount, t } from './text.svelte.ts';
	import { positionText } from './verdict.ts';

	type Props = {
		/** Percent of the range from its low; `null`: no range, or no price. */
		range: string | null;
		position: Position;
		provisional: boolean;
	};
	let { range, position, provisional }: Props = $props();

	const below = $derived(range !== null && Number(range) < 0);
	const above = $derived(range !== null && Number(range) > 100);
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
</script>

{#if range === null}
	<span data-range="none">{words}</span>
{:else}
	<span
		class="range"
		role="img"
		aria-label={words}
		data-range={below ? 'below' : above ? 'above' : 'in'}
	>
		<span class="arrow" aria-hidden="true">{below ? '◀' : ''}</span>
		<span class="bar" aria-hidden="true">
			<span class="zone buy"></span><span class="zone hold"></span><span class="zone sell"></span>
			<span class="marker" class:outside={below || above} style:left="{markerAt(range)}%" data-marker
			></span>
		</span>
		<span class="words" aria-hidden="true">{words}</span>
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
		display: inline-block;
		width: 0.75rem;
		font-size: 0.75rem;
		line-height: 1;
		color: var(--color-ink);
		text-align: right;
	}
	.bar {
		position: relative;
		display: inline-flex;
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
	.words {
		font-size: 0.875rem;
	}
</style>
