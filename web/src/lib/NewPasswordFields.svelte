<!-- A new password, typed twice. -->
<script lang="ts">
	import Field from './Field.svelte';
	import { PASSWORD_MIN } from './new-password';
	import { t } from './text.svelte';

	let {
		label,
		password = $bindable(),
		again = $bindable()
	}: { label: string; password: string; again: string } = $props();
</script>

<Field
	{label}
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
