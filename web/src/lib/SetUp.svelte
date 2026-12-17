<script lang="ts">
	import Field from './Field.svelte';
	import FormPage from './FormPage.svelte';
	import NewPasswordFields from './NewPasswordFields.svelte';
	import { setUp } from './commands';
	import { checkTwice } from './new-password';
	import { session } from './session.svelte';
	import { language, t } from './text.svelte';

	let code = $state('');
	let name = $state('');
	let password = $state('');
	let again = $state('');

	async function send() {
		checkTwice(password, again);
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
	<NewPasswordFields label={t('password')} bind:password bind:again />
</FormPage>
