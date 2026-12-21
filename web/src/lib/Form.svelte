<!-- The fields of one command, its button, and the answer of the server under the button. -->
<script lang="ts">
	import type { Snippet } from 'svelte';
	import Button from './Button.svelte';
	import type { Refusal } from './commands';
	import { session } from './session.svelte';
	import { t } from './text.svelte';

	type Props = {
		action: string;
		/** What the button reads while the command is under way; "In progress…" when not given. */
		working?: string;
		/** Why the command cannot be sent now, written beside the button (E04-REQ-111). */
		reason?: string | null;
		/** Shown once the command has succeeded. */
		done?: string;
		/** A snippet in place of `done`, for an answer that holds a link. */
		doneLink?: Snippet;
		/** Why this form is there, until the first answer. */
		notice?: Refusal | null;
		wide?: boolean;
		send: () => Promise<void>;
		children?: Snippet;
	};
	let {
		action,
		working,
		reason = null,
		done,
		doneLink,
		notice = null,
		wide = false,
		send,
		children
	}: Props = $props();

	let answer = $state<Refusal | null>(null);
	let sent = $state(false);
	let sending = $state(false);

	async function submit(event: SubmitEvent) {
		event.preventDefault();
		// Inactive or working: Enter in a field does nothing either (E04-REQ-112, 113).
		if (sending || reason !== null) return;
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
		{#if notice && !sent}
			<p class="rounded bg-error-soft px-3 py-2 text-sm wrap-anywhere text-error">{notice.text()}</p>
		{/if}
	</div>
	<div class="flex flex-wrap items-center gap-x-3 gap-y-1">
		<Button
			type="submit"
			filled
			label={action}
			{reason}
			working={sending}
			workingLabel={working ?? t('button-working')}
			class={['px-4 py-2 font-medium', wide && 'w-full'].filter(Boolean).join(' ')}
		/>
	</div>
	<!-- The answer stands under the button that asked for it (owner's trial of 0.1.0-rc.2). -->
	<div role="alert">
		{#if sent && answer}
			<p class="rounded bg-error-soft px-3 py-2 text-sm wrap-anywhere text-error">{answer.text()}</p>
		{/if}
	</div>
	<div role="status">
		{#if sent && !sending && !answer}
			{#if doneLink}<p class="text-sm">{@render doneLink()}</p>
			{:else if done}<p class="text-sm">{done}</p>{/if}
		{/if}
	</div>
</form>
