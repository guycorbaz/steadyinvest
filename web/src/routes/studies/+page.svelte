<!-- E03-REQ-20 — the studies: state, the zone and the ratio of the latest validation, its date
     and validator, who edits now, the number of notes (corrections included). E04-REQ-68 — a mark
     beside the state of a study with new data waiting. -->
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

<!-- The mark of new data, in words beside the state, never by colour alone. -->
{#snippet waiting(line: server.StudyLine)}
	{#if line.new_data}
		<span class="ml-2 rounded border border-primary px-1.5 text-xs text-primary" data-new-data>
			{t('study-new-data-mark')}
		</span>
	{/if}
{/snippet}

<div class="flex flex-wrap items-center justify-between gap-4">
	<h1 class="text-2xl font-semibold">{t('studies-title')}</h1>
	<!-- E03-REQ-165 — the glossary explains every term of a study. -->
	<a href="/glossary" class="mr-auto text-sm underline underline-offset-4" data-glossary>{t('glossary-link')}</a>
	{#if changes}
		<!-- A phone reads and adds notes; a study is created on a wider screen (UX review, item 4). -->
		<a
			href="/studies/new"
			class="button-filled px-4 py-2 font-medium max-sm:hidden"
		>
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
		<!-- Below 640 px, each study is a card: no column is cut (UX review, item 3). -->
		<ul class="mt-6 space-y-3 sm:hidden" aria-label={t('studies-title')}>
			{#each studies as line (line.id)}
				<li class="rounded-lg border border-line bg-white px-4 py-3 text-sm" data-card>
					<a
						href="/studies/{line.id}"
						class="font-medium text-primary underline-offset-4 hover:underline"
					>
						{line.company_name ?? line.symbol}
					</a>
					<span class="text-muted">· {line.symbol}</span>
					<dl class="mt-2 grid grid-cols-[auto_1fr] gap-x-3 gap-y-1">
						<dt class="text-muted">{t('studies-state')}</dt>
						<dd>{stateOf(line)}{@render waiting(line)}</dd>
						<dt class="text-muted">{t('studies-zone')}</dt>
						<dd>{line.zone ? positionText(line.zone) : t('study-none')}</dd>
						<dt class="text-muted">{t('studies-ratio')}</dt>
						<dd>{line.ratio ? ratioText(line.ratio) : t('study-none')}</dd>
						<dt class="text-muted">{t('studies-validated')}</dt>
						<dd>
							{line.validated_at
								? t('studies-validated-on', {
										date: momentDay(line.validated_at),
										name: line.validated_by ?? ''
									})
								: t('study-none')}
						</dd>
						{#if line.editor}
							<dt class="text-muted">{t('studies-editor')}</dt>
							<dd>{line.editor}</dd>
						{/if}
						<dt class="text-muted">{t('studies-notes')}</dt>
						<dd class="tabular-nums">{line.notes}</dd>
					</dl>
				</li>
			{/each}
		</ul>
		<div class="mt-8 overflow-x-auto max-sm:hidden">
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
							<td class="px-3 py-2">{stateOf(line)}{@render waiting(line)}</td>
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
							<td class="px-3 py-2 tabular-nums">{line.notes}</td>
						</tr>
					{/each}
				</tbody>
			</table>
		</div>
	{/if}
{/if}
