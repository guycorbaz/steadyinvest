<!-- E03-REQ-20 — the studies: state, the zone and the ratio of the latest validation, its date
     and validator, who edits now; the notes column stays "—" until notes exist. -->
<script lang="ts">
	import { onMount } from 'svelte';
	import * as server from '#lib/commands.ts';
	import { session } from '#lib/session.svelte.ts';
	import { momentDay, t } from '#lib/text.svelte.ts';
	import { positionText, ratioText } from '#lib/verdict.ts';

	let studies = $state<server.StudyLine[] | null>(null);
	let refusal = $state<server.Refusal | null>(null);
	const changes = $derived(session.installation?.member?.access_level !== 'read_only');

	function stateOf(line: server.StudyLine): string {
		if (line.state === 'validated') return t('study-state-validated');
		if (line.state === 'changed') return t('study-state-changed');
		return t('study-state-draft');
	}

	onMount(async () => {
		refusal = await session.attempt(async () => {
			studies = (await server.readStudies()).studies;
		});
	});
</script>

<svelte:head><title>{t('studies-title')} · {t('app-name')}</title></svelte:head>

<div class="flex flex-wrap items-center justify-between gap-4">
	<h1 class="text-2xl font-semibold">{t('studies-title')}</h1>
	{#if changes}
		<a href="/studies/new" class="rounded bg-primary px-4 py-2 font-medium text-white hover:bg-primary-dark">
			{t('studies-new')}
		</a>
	{/if}
</div>
<div role="alert">
	{#if refusal}
		<p class="mt-4 rounded bg-error-soft px-3 py-2 text-sm text-error">{refusal.text()}</p>
	{/if}
</div>

{#if studies}
	{#if studies.length === 0}
		<p class="mt-8">{t('studies-empty')}</p>
	{:else}
		<div class="mt-8 overflow-x-auto">
			<table class="w-full rounded-lg border border-line bg-white text-left text-sm">
				<thead class="border-b border-line">
					<tr>
						<th scope="col" class="px-3 py-2">{t('studies-company')}</th>
						<th scope="col" class="px-3 py-2">{t('studies-ticker')}</th>
						<th scope="col" class="px-3 py-2">{t('studies-state')}</th>
						<th scope="col" class="px-3 py-2">{t('studies-zone')}</th>
						<th scope="col" class="px-3 py-2">{t('studies-ratio')}</th>
						<th scope="col" class="px-3 py-2">{t('studies-validated')}</th>
						<th scope="col" class="px-3 py-2">{t('studies-editor')}</th>
						<th scope="col" class="px-3 py-2">{t('studies-notes')}</th>
					</tr>
				</thead>
				<tbody class="divide-y divide-line">
					{#each studies as line (line.id)}
						<tr>
							<th scope="row" class="px-3 py-2 font-normal">
								<a href="/studies/{line.id}" class="font-medium text-primary underline-offset-4 hover:underline">
									{line.company_name ?? line.symbol}
								</a>
							</th>
							<td class="px-3 py-2">{line.symbol}</td>
							<td class="px-3 py-2">{stateOf(line)}</td>
							<td class="px-3 py-2">{line.zone ? positionText(line.zone) : t('study-none')}</td>
							<td class="px-3 py-2">{line.ratio ? ratioText(line.ratio) : t('study-none')}</td>
							<td class="px-3 py-2">
								{line.validated_at
									? t('studies-validated-on', {
											date: momentDay(line.validated_at),
											name: line.validated_by ?? ''
										})
									: t('study-none')}
							</td>
							<td class="px-3 py-2">{line.editor ?? t('study-none')}</td>
							<td class="px-3 py-2">{line.notes ?? t('study-none')}</td>
						</tr>
					{/each}
				</tbody>
			</table>
		</div>
	{/if}
{/if}
