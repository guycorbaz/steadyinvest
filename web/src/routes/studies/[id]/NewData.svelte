<!-- E04-REQ-67 — the band of the new data that wait beside the study: the newest year new to it,
     or revised figures alone, and that the judgments are unchanged. "Review" shows each waiting
     value beside the value the study uses, for reading: the study keeps its values until a member
     applies a line (story 7). Neutral words (INV-8). -->
<script lang="ts">
	import type * as server from '#lib/commands.ts';
	import { amount, t } from '#lib/text.svelte.ts';

	let { data, kindName }: { data: server.NewData; kindName: (kind: server.YearlyKind) => string } =
		$props();
	let open = $state(false);

	const band = $derived(
		data.year === null ? t('new-data-revised') : t('new-data-year', { year: String(data.year) })
	);

	function shown(value: server.ShownValue | null): string {
		return value ? `${amount(value.value)} ${value.currency}` : t('new-data-none');
	}
</script>

<section
	aria-labelledby="new-data-band"
	class="mt-4 rounded-lg border border-primary bg-white px-4 py-2"
	data-new-data-band
>
	<div class="flex flex-wrap items-center gap-3">
		<p id="new-data-band">{band}</p>
		<button
			type="button"
			aria-expanded={open}
			aria-controls="new-data-lines"
			onclick={() => (open = !open)}
			class="rounded border border-field bg-white px-3 py-1 hover:bg-surface"
		>
			{t('new-data-review')}
		</button>
	</div>
	{#if open}
		<div id="new-data-lines" class="mt-3 overflow-x-auto">
			<p class="max-w-prose text-sm text-muted">{t('new-data-explanation')}</p>
			<table class="mt-2 text-left text-sm">
				<thead class="border-b border-line">
					<tr>
						<th scope="col" class="px-3 py-1">{t('new-data-figure')}</th>
						<th scope="col" class="px-3 py-1 text-right">{t('new-data-in-use')}</th>
						<th scope="col" class="px-3 py-1 text-right">{t('new-data-waiting')}</th>
					</tr>
				</thead>
				<tbody class="divide-y divide-line">
					{#each data.lines as line (`${line.kind} ${line.year}`)}
						<tr data-line="{line.kind} {line.year}">
							<th scope="row" class="px-3 py-1 font-normal">{kindName(line.kind)} {line.year}</th>
							<td class="px-3 py-1 text-right tabular-nums">{shown(line.in_use)}</td>
							<td class="px-3 py-1 text-right tabular-nums">{shown(line.waiting)}</td>
						</tr>
					{/each}
				</tbody>
			</table>
		</div>
	{/if}
</section>
