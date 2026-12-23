<!-- E03-REQ-77 to 82 — the verdict bar, kept in view at the top of the study: the zone or where the
     price stands outside the forecast range, the price and its date, the upside/downside ratio and
     the projected return. Saturated colour goes to the three zones only (screens, section 1), and
     in full only when the study is validated and every input is checked and fresh (screens §4);
     otherwise the box is hatched and says "Provisional" in text with the date of its data and why. Text on a zone is dark ink. The state of the
     study follows in text (E03-REQ-101). A stale price says so beside its date, and a failed last
     update gives its cause (E04-REQ-43, 51). The latest validation read at the latest price, as the
     studies list shows it (story 3.13): for a study unchanged since, the bar says it already and
     only the position in the forecast range joins it; for a changed one, the bar is titled « With
     the current judgments » and the validated reading follows below the state. -->
<script lang="ts">
	import type { Study } from '#lib/commands.ts';
	import RangeBar from '#lib/RangeBar.svelte';
	import { amount, shortDay, t } from '#lib/text.svelte.ts';
	import {
		integrityText,
		isFull,
		positionText,
		priceText,
		ratioText,
		rereadText,
		returnText,
		stateText,
		updateFailedText,
		zoneNowText
	} from '#lib/verdict.ts';

	/** `label` names a second bar on the page, such as that of an earlier revision. `confirm`, when
	 * the reader may: « Confirm the new range » of a validation read again (E01-REQ-41). */
	let {
		study,
		label,
		confirm
	}: { study: Study; label?: string; confirm?: (rereading: string) => void } = $props();
	const rereading = $derived(study.validation?.rereading ?? null);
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
	/** Story 3.13 (E03-REQ-183, 186) — the latest validation at the latest price, as the list of
	 * studies shows it: one computation of the server. */
	const atPrice = $derived(study.validation?.at_price ?? null);
	/** Changed since the validation: the two readings differ, and each says its judgments. */
	const changed = $derived(study.state === 'changed' && atPrice !== null);
	const atPriceText = $derived.by(() => {
		if (!atPrice) return '';
		if (!study.price) return t('validation-at-price-none');
		return t('validation-at-price', {
			date: shortDay(study.price.date),
			zone: zoneNowText(atPrice.position, atPrice.provisional, atPrice.split_waiting),
			ratio: ratioText(atPrice.ratio),
			return: atPrice.return === null ? t('study-none') : `${amount(atPrice.return)} %`
		});
	});
</script>

<section aria-label={label ?? t('verdict-title')} class="rounded-lg border border-line bg-white px-4 py-2 text-sm">
	{#if verdict}
		{#if changed}<p class="mb-1 font-medium" data-current-judgments>{t('verdict-current-judgments')}</p>{/if}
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
			{#if atPrice && !changed && atPrice.range !== null}
				<p data-at-price>
					<RangeBar compact range={atPrice.range} position={atPrice.position} provisional={atPrice.provisional} />
				</p>
			{/if}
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
	<!-- E01-REQ-38 to 41 — read again under the current method: unchanged, or the range moved and
	     by how much, to review until a member confirms it. -->
	{#if rereading}
		<p
			class="mt-1 flex flex-wrap items-center gap-x-3 gap-y-1"
			class:font-semibold={rereading.to_review}
			data-rereading={rereading.to_review ? 'to_review' : rereading.range_moved ? 'confirmed' : 'unchanged'}
		>
			<span>{rereadText(rereading)}</span>
			{#if rereading.to_review && confirm}
				<button type="button" class="button min-h-6 px-2 max-sm:min-h-8" onclick={() => confirm(rereading.id)}>
					{t('study-reread-confirm')}
				</button>
			{/if}
		</p>
	{/if}
	<!-- E01-REQ-27, Q-C — a validation made before ssg-1.7.0 is read from the trend line. -->
	{#if atPrice?.start_of_its_rule}
		<p class="mt-1 text-muted" data-start-rule>{t('study-start-of-its-rule')}</p>
	{/if}
	{#if atPrice && changed}
		<p class="mt-1 flex flex-wrap items-center gap-x-3 gap-y-1" data-at-price>
			<span data-at-price-text>{atPriceText}</span>
			{#if study.price}<RangeBar compact range={atPrice.range} position={atPrice.position} provisional={atPrice.provisional} />{/if}
		</p>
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
