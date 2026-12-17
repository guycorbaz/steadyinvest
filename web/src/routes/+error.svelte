<script lang="ts">
	import { page } from '$app/state';
	import { t } from '#lib/text.svelte.ts';

	const title = $derived(page.status === 404 ? t('page-not-found') : t('page-failed'));
</script>

<svelte:head><title>{title} · {t('app-name')}</title></svelte:head>

<h1 class="text-2xl font-semibold">{title}</h1>
<p class="mt-4"><a href="/" class="text-primary underline">{t('back-home')}</a></p>
