<!-- One short form in the middle of the page, before anything else is open. -->
<script lang="ts">
	import type { ComponentProps } from 'svelte';
	import Form from './Form.svelte';
	import LanguageChoice from './LanguageChoice.svelte';
	import { t } from './text.svelte';

	import { session } from './session.svelte';

	/** `leave`: someone is signed in and may prefer to sign out. */
	type Props = { title: string; explanation?: string; leave?: boolean } & Omit<
		ComponentProps<typeof Form>,
		'done' | 'wide'
	>;
	let { title, explanation, leave = false, ...form }: Props = $props();
</script>

<svelte:head><title>{title} · {t('app-name')}</title></svelte:head>

<main
	tabindex="-1"
	{@attach session.welcome}
	class="outline-none mx-auto flex min-h-screen max-w-sm flex-col justify-center gap-6 px-4 py-10">
	<div class="flex items-center justify-between">
		<p class="text-lg font-semibold text-primary">{t('app-name')}</p>
		<LanguageChoice />
	</div>
	<div class="space-y-5 rounded-lg border border-line bg-white p-6">
		<h1 class="text-xl font-semibold">{title}</h1>
		{#if explanation}<p class="text-sm">{explanation}</p>{/if}
		<Form {...form} wide />
	</div>
	{#if leave}
		{#if session.notice}
			<p role="alert" class="text-center text-sm text-error">{session.notice.text()}</p>
		{/if}
		<button type="button" onclick={() => session.signOut()} class="text-sm text-primary underline">
			{t('sign-out')}
		</button>
	{/if}
	<p class="text-center text-sm text-muted">{t('app-notice')}</p>
</main>
