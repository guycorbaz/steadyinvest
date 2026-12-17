<script lang="ts">
	import type { Refusal } from './commands';
	import { asRefusal, session } from './session.svelte';
	import { language, LANGUAGES, t, type Language } from './text.svelte';

	const id = $props.id();
	let refusal = $state<Refusal | null>(null);

	async function choose(event: Event & { currentTarget: HTMLSelectElement }) {
		const list = event.currentTarget;
		refusal = null;
		try {
			await session.chooseLanguage(list.value as Language);
		} catch (e) {
			refusal = asRefusal(e);
			list.value = language();
		}
	}
</script>

<div class="flex items-center gap-2 text-sm">
	{#if refusal}<span role="alert" class="text-error">{refusal.text()}</span>{/if}
	<label for={id} class="sr-only">{t('language')}</label>
	<select {id} value={language()} onchange={choose} class="rounded border border-field bg-white px-2 py-1">
		{#each LANGUAGES as code (code)}
			<option value={code} lang={code}>{t(`language-${code}`)}</option>
		{/each}
	</select>
</div>
