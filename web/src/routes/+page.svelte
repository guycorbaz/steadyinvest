<script lang="ts">
	import { session } from '#lib/session.svelte.ts';
	import { t } from '#lib/text.svelte.ts';

	const member = $derived(session.installation?.member);
</script>

<svelte:head><title>{t('app-name')}</title></svelte:head>

{#if member}
	<h1 class="text-2xl font-semibold">{t('home-title', { name: member.name })}</h1>
	<p class="mt-4">{t('home-empty')}</p>
	<p class="mt-2 text-muted">
		{t('home-access-level', {
			level: t(`access-level-${member.access_level.replaceAll('_', '-')}`)
		})}
	</p>
{/if}
