<script lang="ts">
	import { changePassword } from '#lib/commands.ts';
	import Field from '#lib/Field.svelte';
	import Form from '#lib/Form.svelte';
	import { checkTwice } from '#lib/new-password.ts';
	import NewPasswordFields from '#lib/NewPasswordFields.svelte';
	import { t } from '#lib/text.svelte.ts';

	let current = $state('');
	let password = $state('');
	let again = $state('');

	async function send() {
		checkTwice(password, again);
		await changePassword(current, password);
		current = password = again = '';
	}
</script>

<svelte:head><title>{t('menu-own-account')} · {t('app-name')}</title></svelte:head>

<h1 class="text-2xl font-semibold">{t('menu-own-account')}</h1>
<section class="mt-6 max-w-md">
	<Form action={t('password-change')} done={t('password-changed')} {send}>
		<Field
			label={t('password-current')}
			bind:value={current}
			type="password"
			autocomplete="current-password"
		/>
		<NewPasswordFields label={t('password-new')} bind:password bind:again />
	</Form>
</section>
