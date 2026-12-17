<!-- The fields of one command, its button, and the answer of the server. -->
<script lang="ts">
	import type { Snippet } from 'svelte';
	import type { Refusal } from './commands';
	import { session } from './session.svelte';

	type Props = {
		action: string;
		/** Shown once the command has succeeded. */
		done?: string;
		/** Why this form is there, until the first answer. */
		notice?: Refusal | null;
		wide?: boolean;
		send: () => Promise<void>;
		children?: Snippet;
	};
	let { action, done, notice = null, wide = false, send, children }: Props = $props();

	let answer = $state<Refusal | null>(null);
	let sent = $state(false);
	let sending = $state(false);
	const refusal = $derived(sent ? answer : notice);

	async function submit(event: SubmitEvent) {
		event.preventDefault();
		if (sending) return;
		sending = true;
		sent = true;
		answer = null;
		answer = await session.attempt(send);
		sending = false;
	}
</script>

<form onsubmit={submit} class="space-y-5">
	{@render children?.()}
	<div role="alert">
		{#if refusal}
			<p class="rounded bg-error-soft px-3 py-2 text-sm wrap-anywhere text-error">{refusal.text()}</p>
		{/if}
	</div>
	<button
		type="submit"
		disabled={sending}
		class={[
			'rounded bg-primary px-4 py-2 font-medium text-white hover:bg-primary-dark disabled:opacity-60',
			wide && 'w-full'
		]}
	>
		{action}
	</button>
	<div role="status">
		{#if done && sent && !sending && !answer}<p class="text-sm">{done}</p>{/if}
	</div>
</form>
