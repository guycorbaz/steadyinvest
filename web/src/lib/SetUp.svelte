<script lang="ts">
	import Field from './Field.svelte';
	import FormPage from './FormPage.svelte';
	import { Refusal, setUp } from './commands';
	import { session } from './session.svelte';
	import { language, t } from './text.svelte';

	// The server decides; this number is only the hint shown before.
	const PASSWORD_MIN = 12;

	let code = $state('');
	let name = $state('');
	let password = $state('');
	let again = $state('');

	async function send() {
		if (password !== again) throw new Refusal('passwords_differ');
		await session.enter((await setUp(code, name, password, language())).member);
	}
</script>

<FormPage
	title={t('setup-title')}
	explanation={t('setup-explanation')}
	action={t('setup-action')}
	{send}
>
	<Field
		label={t('setup-code')}
		bind:value={code}
		autocomplete="off"
		autocapitalize="characters"
		spellcheck="false"
	/>
	<Field label={t('name')} bind:value={name} autocomplete="username" autocapitalize="words" />
	<Field
		label={t('password')}
		hint={t('setup-password-hint', { min: PASSWORD_MIN })}
		bind:value={password}
		type="password"
		autocomplete="new-password"
	/>
	<Field
		label={t('setup-password-again')}
		bind:value={again}
		type="password"
		autocomplete="new-password"
	/>
</FormPage>
