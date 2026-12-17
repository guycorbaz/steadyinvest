<!-- E03-REQ-01, E03-REQ-02 — the key is typed here and never shown again. -->
<script lang="ts">
	import { onMount } from 'svelte';
	import { readProvider, Refusal, saveProviderKey } from '#lib/commands.ts';
	import Field from '#lib/Field.svelte';
	import Form from '#lib/Form.svelte';
	import { session } from '#lib/session.svelte.ts';
	import { t } from '#lib/text.svelte.ts';

	let ready = $state(false);
	let refusal = $state<Refusal | null>(null);
	let keySaved = $state(false);
	let key = $state('');

	async function read() {
		keySaved = (await readProvider()).key_saved;
		ready = true;
	}

	async function save() {
		await saveProviderKey(key);
		key = '';
		keySaved = true;
	}

	onMount(async () => {
		refusal = await session.attempt(read);
	});
</script>

<svelte:head><title>{t('provider-title')} · {t('app-name')}</title></svelte:head>

<h1 class="text-2xl font-semibold">{t('provider-title')}</h1>
<div role="alert">
	{#if refusal}
		<p class="mt-4 rounded bg-error-soft px-3 py-2 text-sm text-error">{refusal.text()}</p>
	{/if}
</div>

{#if ready}
	<section class="mt-4 max-w-md space-y-5">
		<p>{t('provider-explanation')}</p>
		<p class="font-medium">{keySaved ? t('provider-key-saved') : t('provider-key-none')}</p>
		<Form action={t('provider-save')} done={t('provider-saved')} send={save}>
			<Field
				label={t('provider-key')}
				hint={t('provider-key-hint')}
				bind:value={key}
				type="password"
				autocomplete="off"
				autocapitalize="none"
				spellcheck="false"
			/>
		</Form>
	</section>
{/if}
