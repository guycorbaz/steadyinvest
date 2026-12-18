<!-- E03-REQ-103 to 105 — the validation beside the present figures: the band when the zone, a
     criterion or the method version changed, and each validated figure beside its value now.
     A difference is said in text, never by colour alone. -->
<script lang="ts">
	import type { Study } from '#lib/commands.ts';
	import { momentDay, t } from '#lib/text.svelte.ts';
	import { bandText, rowName, rowValue } from '#lib/verdict.ts';

	let { study }: { study: Study } = $props();
	let open = $state(false);
	const band = $derived(bandText(study));
</script>

{#if study.validation}
	{@const validation = study.validation}
	<section class="mt-3 text-sm" aria-label={t('validation-title')}>
		{#if band}
			<p class="rounded border-2 border-ink bg-white px-3 py-2 font-semibold" data-band>{band}</p>
		{/if}
		<button
			type="button"
			class="mt-2 rounded border border-field bg-white px-3 py-1 hover:bg-surface"
			aria-expanded={open}
			aria-controls="comparison"
			onclick={() => (open = !open)}
		>
			{t('validation-compare')}
		</button>
		<div id="comparison">
			{#if open}
				<table class="mt-2 w-full rounded-lg border border-line bg-white text-left">
					<caption class="px-3 py-2 text-left font-semibold">
						{t('validation-compare-title', { date: momentDay(validation.at) })}
					</caption>
					<thead class="border-b border-line">
						<tr>
							<th scope="col" class="px-3 py-1">{t('validation-figure')}</th>
							<th scope="col" class="px-3 py-1">{t('validation-at-validation')}</th>
							<th scope="col" class="px-3 py-1">{t('validation-now')}</th>
							<th scope="col" class="px-3 py-1"><span class="sr-only">{t('validation-differs')}</span></th>
						</tr>
					</thead>
					<tbody class="divide-y divide-line">
						{#each validation.rows as row (row.key)}
							<tr data-differs={row.differs}>
								<th scope="row" class="px-3 py-1 font-normal">{rowName(row.key)}</th>
								<td class="px-3 py-1">{rowValue(row, 'validated')}</td>
								<td class="px-3 py-1" class:font-semibold={row.differs}>{rowValue(row, 'present')}</td>
								<td class="px-3 py-1">{row.differs ? t('validation-differs') : t('validation-same')}</td>
							</tr>
						{/each}
					</tbody>
				</table>
			{/if}
		</div>
	</section>
{/if}
