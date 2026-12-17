<script lang="ts">
	import { onMount } from 'svelte';
	import Choice from '#lib/Choice.svelte';
	import { readMail, Refusal, saveMail, sendTestMail } from '#lib/commands.ts';
	import Field from '#lib/Field.svelte';
	import Form from '#lib/Form.svelte';
	import { session } from '#lib/session.svelte.ts';
	import { t } from '#lib/text.svelte.ts';

	let ready = $state(false);
	let refusal = $state<Refusal | null>(null);
	let passwordSet = $state(false);
	let host = $state('');
	let port = $state('587');
	let encryption = $state('starttls');
	let user = $state('');
	let password = $state('');
	let sender = $state('');
	let to = $state('');

	async function read() {
		const { settings, password_set } = await readMail();
		passwordSet = password_set;
		if (settings) {
			({ host, encryption, user, sender } = settings);
			port = String(settings.port);
		}
		ready = true;
	}

	async function save() {
		if (Number(port) < 1 || Number(port) > 65535) throw new Refusal('invalid_server');
		await saveMail({ host, port: Number(port), encryption, user, sender, password });
		password = '';
		passwordSet = user.trim() !== '';
	}

	onMount(async () => {
		refusal = await session.attempt(read);
	});
</script>

<svelte:head><title>{t('mail-title')} · {t('app-name')}</title></svelte:head>

<h1 class="text-2xl font-semibold">{t('mail-title')}</h1>
<div role="alert">
	{#if refusal}
		<p class="mt-4 rounded bg-error-soft px-3 py-2 text-sm text-error">{refusal.text()}</p>
	{/if}
</div>

{#if ready}
	<section class="mt-4 max-w-md space-y-5">
		<p>{t('mail-explanation')}</p>
		<Form action={t('mail-save')} done={t('mail-saved')} send={save}>
			<Field label={t('mail-host')} bind:value={host} autocomplete="off" autocapitalize="none" />
			<Choice
				label={t('mail-encryption')}
				bind:value={encryption}
				options={[
					{ value: 'starttls', text: t('mail-encryption-starttls') },
					{ value: 'tls', text: t('mail-encryption-tls') },
					{ value: 'none', text: t('mail-encryption-none') }
				]}
			/>
			<Field label={t('mail-port')} bind:value={port} inputmode="numeric" pattern="[0-9]+" autocomplete="off" />
			<Field
				label={t('mail-user')}
				hint={t('mail-user-hint')}
				bind:value={user}
				required={false}
				autocomplete="off"
				autocapitalize="none"
			/>
			{#if user.trim()}
				<Field
					label={t('mail-password')}
					hint={passwordSet ? t('mail-password-kept') : t('mail-password-hint')}
					bind:value={password}
					required={!passwordSet}
					type="password"
					autocomplete="new-password"
				/>
			{/if}
			<Field label={t('mail-sender')} bind:value={sender} autocomplete="off" autocapitalize="none" />
		</Form>
	</section>

	<section class="mt-10 max-w-md space-y-4">
		<h2 class="text-xl font-semibold">{t('mail-test-title')}</h2>
		<p>{t('mail-test-explanation')}</p>
		<Form action={t('mail-test-send')} done={t('mail-test-sent')} send={() => sendTestMail(to)}>
			<Field label={t('mail-test-to')} bind:value={to} type="email" autocomplete="email" />
		</Form>
	</section>
{/if}
