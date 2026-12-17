<!-- One short form in the middle of the page, for the visitor who is not signed in. -->
<script lang="ts">
	import type { Snippet } from 'svelte';
	import type { Refusal } from './commands';
	import { asRefusal } from './session.svelte';
	import { t } from './text.svelte';
	import LanguageChoice from './LanguageChoice.svelte';

	type Props = {
		title: string;
		explanation?: string;
		action: string;
		/** Why this page is there, until the first answer. */
		notice?: Refusal | null;
		send: () => Promise<void>;
		children: Snippet;
	};
	let { title, explanation, action, notice = null, send, children }: Props = $props();

	let answer = $state<Refusal | null>(null);
	let sent = $state(false);
	const refusal = $derived(sent ? answer : notice);
	let sending = $state(false);

	async function submit(event: SubmitEvent) {
		event.preventDefault();
		if (sending) return;
		sending = true;
		sent = true;
		answer = null;
		try {
			await send();
		} catch (e) {
			answer = asRefusal(e);
		} finally {
			sending = false;
		}
	}
</script>

<svelte:head><title>{title} · {t('app-name')}</title></svelte:head>

<main class="mx-auto flex min-h-screen max-w-sm flex-col justify-center gap-6 px-4 py-10">
	<div class="flex items-center justify-between">
		<p class="text-lg font-semibold text-primary">{t('app-name')}</p>
		<LanguageChoice />
	</div>
	<form onsubmit={submit} class="space-y-5 rounded-lg border border-line bg-white p-6">
		<h1 class="text-xl font-semibold">{title}</h1>
		{#if explanation}<p class="text-sm">{explanation}</p>{/if}
		{@render children()}
		<div role="alert">
			{#if refusal}
				<p class="rounded bg-error-soft px-3 py-2 text-sm text-error">{refusal.text()}</p>
			{/if}
		</div>
		<button
			type="submit"
			disabled={sending}
			class="w-full rounded bg-primary px-4 py-2 font-medium text-white hover:bg-primary-dark disabled:opacity-60"
		>
			{action}
		</button>
	</form>
	<p class="text-center text-sm text-muted">{t('app-notice')}</p>
</main>
