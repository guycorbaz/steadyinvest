<!-- E04-REQ-29, 32 — the splits of a security that a member has to decide, each with what it
     suspends, and those announced. The studies level rejects one here, after a question: nothing
     takes it back. The page keeps this component while its security is shown, so that an answer is
     always said, also when the last split has gone. -->
<script lang="ts">
	import { tick } from 'svelte';
	import * as server from './commands.ts';
	import { session } from './session.svelte.ts';
	import { t } from './text.svelte.ts';
	import { splitNames, splitText } from './verdict.ts';

	type Props = {
		splits: server.OpenSplit[];
		/** Read the page again: a split no longer waits. */
		read: () => Promise<void>;
		/** Run a command of the page; a refusal comes back. */
		attempt?: (work: () => Promise<void>) => Promise<server.Refusal | null>;
	};
	let { splits, read, attempt = (work) => session.attempt(work) }: Props = $props();

	const changes = $derived(session.installation?.member?.access_level !== 'read_only');
	let asking = $state<server.OpenSplit | null>(null);
	let dialog = $state<HTMLDialogElement | null>(null);
	let sending = $state(false);
	let refusal = $state<server.Refusal | null>(null);
	/** What became of the last decision. */
	let said = $state<string | null>(null);
	let message = $state<HTMLElement | null>(null);
	const id = $props.id();

	$effect(() => {
		if (asking && dialog && !dialog.open) dialog.showModal();
	});

	function ask(split: server.OpenSplit) {
		refusal = null;
		said = null;
		asking = split;
	}

	/** The button that had the focus may be gone: the focus goes to what happened. */
	async function say(text: string) {
		said = text;
		await tick();
		message?.focus();
	}

	function closed() {
		// A browser closes a dialog on a second Escape, whatever the page says: until the answer is
		// there, the question stays.
		if (sending) return void dialog?.showModal();
		const gone = refusal?.code === 'no_waiting_split' ? refusal : null;
		asking = null;
		if (gone) void say(gone.text());
	}

	async function reject() {
		const split = asking;
		if (!split || sending) return;
		sending = true;
		refusal = null;
		// A session that ended is no refusal, and rejected nothing: only the answer says it is done.
		let rejected = false;
		const refused = await attempt(async () => {
			await server.rejectSplit(split.id);
			rejected = true;
		});
		refusal = refused;
		sending = false;
		if (refused) {
			// Another member decided meanwhile, or the feed changed: the page shows what is.
			if (refused.code === 'no_waiting_split') await attempt(read);
			return;
		}
		dialog?.close();
		if (!rejected) return;
		await say(t('split-rejected', splitNames(split)));
		await attempt(read);
	}

	const button =
		'rounded border border-field bg-white px-3 py-1 hover:bg-surface disabled:opacity-60';
</script>

{#each splits as split (split.id)}
	<p class="flex flex-wrap items-center gap-x-3 gap-y-1 text-sm" data-split={split.state}>
		<span
			>{#if split.state !== 'announced'}<span aria-hidden="true">⚠</span>{/if}
			{splitText(split)}</span
		>
		{#if changes && split.state !== 'announced'}
			<!-- A phone reads: it decides nothing (E03-REQ-116). -->
			<button
				type="button"
				class="{button} max-sm:hidden"
				aria-label={t('split-reject-of', splitNames(split))}
				onclick={() => ask(split)}>{t('split-reject')}</button
			>
		{/if}
	</p>
{/each}
{#if said}
	<p bind:this={message} tabindex="-1" class="text-sm" data-split="said">{said}</p>
{/if}
{#if asking}
	<dialog
		bind:this={dialog}
		oncancel={(e) => sending && e.preventDefault()}
		onclose={closed}
		aria-labelledby="{id}-title"
		aria-describedby="{id}-text"
		data-split="question"
		class="m-auto max-w-md rounded-lg border border-line bg-white p-4 text-left text-sm whitespace-normal backdrop:bg-black/30"
	>
		<p id="{id}-title" class="font-semibold">{t('split-reject-title', splitNames(asking))}</p>
		<div id="{id}-text" class="mt-2 space-y-2">
			<p>{t('split-reject-explanation')}</p>
			{#if asking.in_use}<p>{t('split-reject-in-use')}</p>{/if}
			<p>{t('split-reject-final')}</p>
		</div>
		<div role="alert">
			{#if refusal}
				<p class="mt-3 rounded bg-error-soft px-3 py-2 text-error">{refusal.text()}</p>
			{/if}
		</div>
		<div class="mt-4 flex justify-end gap-2">
			<button type="button" class={button} disabled={sending} onclick={() => dialog?.close()}
				>{t('study-end-cancel')}</button
			>
			<button
				type="button"
				class={button}
				disabled={sending || refusal?.code === 'no_waiting_split'}
				onclick={reject}>{t('split-reject')}</button
			>
		</div>
	</dialog>
{/if}
