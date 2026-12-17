<script lang="ts">
	type Props = { label: string; value: string; options: { value: string; text: string }[] };
	let { label, value = $bindable(), options }: Props = $props();
	const id = $props.id();
</script>

<div class="space-y-1">
	<label for={id} class="block text-sm font-medium">{label}</label>
	<select {id} bind:value class="block w-full rounded border border-field bg-white px-3 py-2">
		{#each options as option (option.value)}
			<option value={option.value}>{option.text}</option>
		{/each}
	</select>
</div>
