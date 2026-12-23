<!-- Shared studies, story 16 (E03-REQ-211) — the log of the administration: each deletion of a study,
     newest first, as one sentence with its symbol, member, day and reason. Nothing of the study's
     content is kept, and nothing here changes or removes a line. -->
<script lang="ts">
	import { onMount } from 'svelte';
	import * as server from '#lib/commands.ts';
	import { session } from '#lib/session.svelte.ts';
	import { momentDay, shortMoment, t } from '#lib/text.svelte.ts';

	let lines = $state<server.LogLine[] | null>(null);
	let refusal = $state<server.Refusal | null>(null);

	onMount(async () => {
		refusal = await session.attempt(async () => {
			lines = (await server.readLog()).lines;
		});
	});
</script>

<svelte:head><title>{t('log-title')} · {t('app-name')}</title></svelte:head>

<h1 class="text-2xl font-semibold">{t('log-title')}</h1>
<div role="alert">
	{#if refusal}
		<p class="mt-4 rounded bg-error-soft px-3 py-2 text-sm text-error">{refusal.text()}</p>
	{/if}
</div>

{#if lines}
	<p class="mt-4 max-w-2xl">{t('log-explanation')}</p>
	{#if lines.length === 0}
		<p class="mt-6 text-muted">{t('log-none')}</p>
	{:else}
		<ul class="mt-6 divide-y divide-line rounded-lg border border-line bg-white">
			{#each lines as line (line.id)}
				<li class="px-4 py-2 whitespace-pre-line wrap-anywhere" title={shortMoment(line.at)} data-log-line>
					{t('log-study-deleted', {
						symbol: line.symbol,
						name: line.by,
						date: momentDay(line.at),
						reason: line.reason
					})}
				</li>
			{/each}
		</ul>
	{/if}
{/if}
