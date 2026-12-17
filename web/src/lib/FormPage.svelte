<!-- One short form in the middle of the page, before anything else is open. -->
<script lang="ts">
	import type { ComponentProps } from 'svelte';
	import Form from './Form.svelte';
	import LanguageChoice from './LanguageChoice.svelte';
	import { t } from './text.svelte';

	type Props = { title: string; explanation?: string } & Omit<
		ComponentProps<typeof Form>,
		'done' | 'wide'
	>;
	let { title, explanation, ...form }: Props = $props();
</script>

<svelte:head><title>{title} · {t('app-name')}</title></svelte:head>

<main class="mx-auto flex min-h-screen max-w-sm flex-col justify-center gap-6 px-4 py-10">
	<div class="flex items-center justify-between">
		<p class="text-lg font-semibold text-primary">{t('app-name')}</p>
		<LanguageChoice />
	</div>
	<div class="space-y-5 rounded-lg border border-line bg-white p-6">
		<h1 class="text-xl font-semibold">{title}</h1>
		{#if explanation}<p class="text-sm">{explanation}</p>{/if}
		<Form {...form} wide />
	</div>
	<p class="text-center text-sm text-muted">{t('app-notice')}</p>
</main>
