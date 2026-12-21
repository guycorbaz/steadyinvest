<!-- E04-REQ-67, 72 to 75 — the band of the new data that wait beside the study: the newest year
     new to it, or revised figures alone, and that the judgments are unchanged. "Review" shows each
     waiting value beside the value the study uses; the lock holder applies or declines each line,
     and every other member reads them. Neutral words (INV-8). -->
<script lang="ts">
	import { tick } from 'svelte';
	import type * as server from '#lib/commands.ts';
	import { bandText, shownValue as shown } from '#lib/newData.ts';
	import { t } from '#lib/text.svelte.ts';

	type Line = server.NewData['lines'][number];
	let {
		data,
		kindName,
		editing,
		suspended,
		decide,
		open = $bindable(false)
	}: {
		data: server.NewData;
		kindName: (kind: server.YearlyKind) => string;
		/** This tab holds the lock: the lines can be applied or declined. */
		editing: boolean;
		/** A split of the security awaits a decision: the lines wait with it (story 8). */
		suspended: boolean;
		/** Apply or decline a line; true once the study that comes back is shown. */
		decide: (line: Line, apply: boolean) => Promise<boolean>;
		/** The lines are shown; the page opens them for a split that waits on them. */
		open?: boolean;
	} = $props();
	/** What the last decision did, said to screen readers. */
	let said = $state('');
	const band = $derived(bandText(data));

	/** A line is applied or declined: it leaves the list, so the focus goes to the next line's
	 * first button, never lost on the page. The study page takes it once no line is left. */
	async function decideLine(line: Line, apply: boolean, place: number) {
		// Only Apply waits for the split: a decline brings nothing in (review of #335).
		if (suspended && apply) return;
		const name = { figure: kindName(line.kind), year: String(line.year) };
		if (!(await decide(line, apply))) return;
		said = t(apply ? 'new-data-applied' : 'new-data-declined', name);
		await tick();
		const buttons = document.querySelectorAll<HTMLButtonElement>('#new-data-lines [data-apply]');
		buttons[Math.min(place, buttons.length - 1)]?.focus();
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
			id="new-data-review"
			aria-expanded={open}
			aria-controls="new-data-lines"
			onclick={() => (open = !open)}
			class="rounded border border-field bg-white px-3 py-1 hover:bg-surface max-sm:min-h-8"
		>
			{t('new-data-review')}
		</button>
	</div>
	<!-- The target of aria-controls stays in the page, hidden while closed. -->
	<div id="new-data-lines" class="mt-3 overflow-x-auto" hidden={!open}>
		<p class="max-w-prose text-sm text-muted">
			{editing ? t('new-data-explanation-editing') : t('new-data-explanation')}
		</p>
		{#if editing && suspended}
			<!-- The buttons stay in the tab order, disabled, with the reason beside them. -->
			<p id="new-data-suspended" class="mt-1 max-w-prose text-sm max-sm:hidden" data-suspended>
				{t('error-split-waiting')}
			</p>
		{/if}
		<table class="mt-2 text-left text-sm">
			<thead class="border-b border-line">
				<tr>
					<th scope="col" class="px-3 py-1">{t('new-data-figure')}</th>
					<th scope="col" class="px-3 py-1 text-right">{t('new-data-in-use')}</th>
					<th scope="col" class="px-3 py-1 text-right">{t('new-data-waiting')}</th>
					{#if editing}
						<!-- The lock holder's tools are for a wide screen, as every other one. -->
						<th scope="col" class="px-3 py-1 max-sm:hidden">{t('new-data-decision')}</th>
					{/if}
				</tr>
			</thead>
			<tbody class="divide-y divide-line">
				{#each data.lines as line, place (line.fact)}
					{@const name = { figure: kindName(line.kind), year: String(line.year) }}
					<tr data-line="{line.kind} {line.year}">
						<th scope="row" class="px-3 py-1 font-normal">{kindName(line.kind)} {line.year}</th>
						<td class="px-3 py-1 text-right tabular-nums">{shown(line.in_use)}</td>
						<td class="px-3 py-1 text-right tabular-nums">{shown(line.waiting)}</td>
						{#if editing}
							<td class="px-3 py-1 max-sm:hidden">
								<span class="flex gap-2">
									<button
										type="button"
										data-apply
										aria-label={t('new-data-apply-of', name)}
										aria-disabled={suspended}
										aria-describedby={suspended ? 'new-data-suspended' : undefined}
										onclick={() => decideLine(line, true, place)}
										class="min-h-6 rounded border border-field px-2 hover:bg-surface aria-disabled:opacity-60"
										>{t('new-data-apply')}</button
									>
									<button
										type="button"
										aria-label={t('new-data-decline-of', name)}
										onclick={() => decideLine(line, false, place)}
										class="min-h-6 rounded border border-field px-2 hover:bg-surface aria-disabled:opacity-60"
										>{t('new-data-decline')}</button
									>
								</span>
							</td>
						{/if}
					</tr>
				{/each}
			</tbody>
		</table>
	</div>
	<p class="sr-only" aria-live="polite">{said}</p>
</section>
