<!-- E02: one's own password. E03-REQ-29: how numbers are shown, apart from the language. -->
<script lang="ts">
	import Choice from '#lib/Choice.svelte';
	import { changePassword } from '#lib/commands.ts';
	import Field from '#lib/Field.svelte';
	import Form from '#lib/Form.svelte';
	import { checkTwice } from '#lib/new-password.ts';
	import NewPasswordFields from '#lib/NewPasswordFields.svelte';
	import { session } from '#lib/session.svelte.ts';
	import { amountIn, NUMBER_FORMATS, numberFormat, t, type NumberFormat } from '#lib/text.svelte.ts';

	let current = $state('');
	let password = $state('');
	let again = $state('');
	let format = $state<string>(numberFormat());
	// Each format is named by an example written in it.
	const formats = NUMBER_FORMATS.map((f) => ({ value: f, text: amountIn(f, '1234.56') }));

	async function send() {
		checkTwice(password, again);
		await changePassword(current, password);
		current = password = again = '';
	}

	async function saveFormat() {
		await session.chooseNumberFormat(format as NumberFormat);
	}
</script>

<svelte:head><title>{t('menu-own-account')} · {t('app-name')}</title></svelte:head>

<h1 class="text-2xl font-semibold">{t('menu-own-account')}</h1>
<section class="mt-6 max-w-md">
	<Form action={t('number-format-save')} done={t('number-format-saved')} send={saveFormat}>
		<Choice label={t('number-format')} bind:value={format} options={formats} />
	</Form>
</section>
<section class="mt-10 max-w-md">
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
