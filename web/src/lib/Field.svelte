<script lang="ts">
	import type { HTMLInputAttributes } from 'svelte/elements';

	type Props = { label: string; hint?: string; value: string } & Omit<HTMLInputAttributes, 'value'>;
	let { label, hint, value = $bindable(), ...rest }: Props = $props();
	const id = $props.id();
</script>

<div class="space-y-1">
	<label for={id} class="block text-sm font-medium">{label}</label>
	<input
		{id}
		bind:value
		required
		aria-describedby={hint ? `${id}-hint` : undefined}
		class="block w-full rounded border border-field bg-white px-3 py-2"
		{...rest}
	/>
	{#if hint}<p id="{id}-hint" class="text-sm text-muted">{hint}</p>{/if}
</div>
