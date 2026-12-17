<script lang="ts">
	import Field from './Field.svelte';
	import FormPage from './FormPage.svelte';
	import { signIn } from './commands';
	import { session } from './session.svelte';
	import { t } from './text.svelte';

	let name = $state('');
	let password = $state('');

	async function send() {
		await session.enter((await signIn(name, password)).member);
	}
</script>

<FormPage title={t('sign-in-title')} action={t('sign-in-action')} notice={session.ended} {send}>
	<Field label={t('name')} bind:value={name} autocomplete="username" autocapitalize="none" />
	<Field label={t('password')} bind:value={password} type="password" autocomplete="current-password" />
</FormPage>
