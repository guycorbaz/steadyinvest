<!-- Shown after a sign-in with a temporary password, instead of everything else. -->
<script lang="ts">
	import FormPage from './FormPage.svelte';
	import NewPasswordFields from './NewPasswordFields.svelte';
	import { changePassword } from './commands';
	import { checkTwice } from './new-password';
	import { session } from './session.svelte';
	import { t } from './text.svelte';

	let password = $state('');
	let again = $state('');

	async function send() {
		checkTwice(password, again);
		await changePassword(null, password);
		session.passwordChosen();
	}
</script>

<FormPage
	title={t('password-temporary-title')}
	explanation={t('password-temporary-explanation')}
	action={t('password-change')}
	leave
	{send}
>
	<NewPasswordFields label={t('password-new')} bind:password bind:again />
</FormPage>
