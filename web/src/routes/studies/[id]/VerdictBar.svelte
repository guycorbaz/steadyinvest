<!-- E03-REQ-77 to 82 — the verdict bar, kept in view at the top of the study: the zone or where the
     price stands outside the forecast range, the price and its date, the upside/downside ratio and
     the projected return. Saturated colour goes to the three zones only (screens, section 1), and
     in full only when the study is validated and every input is checked and fresh (screens §4);
     otherwise the box is hatched and says "Provisional" in text with the date of its data and why. Text on a zone is dark ink. The state of the
     study follows in text (E03-REQ-101). A stale price says so beside its date, and a failed last
     update gives its cause (E04-REQ-43, 51). -->
<script lang="ts">
	import type { Study } from '#lib/commands.ts';
	import { t } from '#lib/text.svelte.ts';
	import {
		integrityText,
		isFull,
		positionText,
		priceText,
		ratioText,
		returnText,
		stateText,
		updateFailedText
	} from '#lib/verdict.ts';

	/** `label` names a second bar on the page, such as that of an earlier revision. */
	let { study, label }: { study: Study; label?: string } = $props();
	const verdict = $derived(study.verdict);
	/** The hue of the zone; outside the range or unknown, no zone colour (no sign by colour). */
	const hue = $derived.by(() => {
		switch (verdict?.position) {
			case 'buy':
				return 'var(--color-zone-buy)';
			case 'hold':
				return 'var(--color-zone-hold)';
			case 'sell':
				return 'var(--color-zone-sell)';
			default:
				return 'var(--color-field)';
		}
	});
	/** The edge of the box: the hue, darker for hold so that it reaches 3:1 on white. */
	const edge = $derived(
		verdict?.position === 'hold' ? 'var(--color-zone-hold-edge)' : hue
	);
	const full = $derived(verdict ? isFull(verdict, study.state) : false);
	const zone = $derived(
		verdict?.position === 'buy' || verdict?.position === 'hold' || verdict?.position === 'sell'
	);
</script>

<section aria-label={label ?? t('verdict-title')} class="rounded-lg border border-line bg-white px-4 py-2 text-sm">
	{#if verdict}
		<div class="flex flex-wrap items-center gap-x-4 gap-y-2">
			<p
				class="verdict rounded px-3 py-1 font-semibold text-ink"
				class:full={full && zone}
				class:hatched={!full}
				class:signal={verdict.position === 'above_forecast_high'}
				style:--zone={hue}
				style:--edge={edge}
				data-position={verdict.position ?? 'unknown'}
				data-integrity={verdict.integrity}
			>
				{positionText(verdict.position)}
			</p>
			<p>{priceText(study.price)}</p>
			<!-- E04-REQ-43 — the cause of a failed last update, beside the price date. -->
			{#if study.last_update}<p data-update-failed>{updateFailedText(study.last_update)}</p>{/if}
			<p>{t('verdict-ratio', { ratio: ratioText(verdict.ratio) })}</p>
			<p>{returnText(verdict)}</p>
			<p class:font-semibold={!full}>{integrityText(verdict, study.price, study.state)}</p>
		</div>
	{:else}
		<p>{t('verdict-unavailable')}</p>
		{#if study.last_update}<p data-update-failed>{updateFailedText(study.last_update)}</p>{/if}
	{/if}
	<!-- E03-REQ-101 — who validated it and when, or since which validation it changed; a draft
	     says so in the header. -->
	{#if study.validation}
		<p class="mt-1" data-state={study.state}>{stateText(study)}</p>
	{/if}
</section>

<style>
	.verdict {
		border: 2px solid var(--edge);
		background-color: white;
	}
	/* A full verdict: the zone's fill, light enough for dark ink (screens, section 6). */
	.verdict.full {
		background-color: color-mix(in srgb, var(--zone) 17%, white);
	}
	/* A provisional verdict: hatched, never the full fill. */
	.verdict.hatched {
		background-image: repeating-linear-gradient(
			135deg,
			color-mix(in srgb, var(--zone) 22%, white) 0 4px,
			white 4px 10px
		);
	}
	/* Above the forecast high: a signal by shape, not by colour. */
	.verdict.signal {
		border-style: double;
		border-width: 4px;
	}
</style>
