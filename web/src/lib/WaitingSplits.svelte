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
		/** What the splits belong to, such as the study: a message never outlives it. */
		owner?: string;
	};
	let { splits, read, attempt = (work) => session.attempt(work), owner = '' }: Props = $props();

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

	/** What is shown, by identity: its owner, and the id and state of each split. */
	const shown = $derived(
		[owner, ...splits.map((s) => `${s.id}:${s.state}:${s.in_use}`)].join(' ')
	);
	/** What the message was said for, once the page has read what the decision changed. */
	let saidFor = '';
	let settling = false;
	// The message speaks of the splits it was said for: it never stays under another study, nor
	// once they change again (the discriminator rule: keyed by identity, not by place).
	$effect.pre(() => {
		const now = shown;
		if (said !== null && !settling && now !== saidFor) said = null;
	});

	function ask(split: server.OpenSplit) {
		refusal = null;
		said = null;
		asking = split;
	}

	/** Refusals that mean the split shown is no longer the one asked about: read again, no Reject. */
	const changed = (code: string | undefined) => code === 'no_waiting_split' || code === 'split_in_use';

	/** The button that had the focus may be gone: the focus goes to what happened. */
	async function say(text: string) {
		said = text;
		saidFor = shown;
		await tick();
		message?.focus();
	}

	/** Say what happened, then read what it changed: that read keeps the message. */
	async function sayAndRead(text: string) {
		const from = owner;
		settling = true;
		try {
			await say(text);
			await attempt(read);
			await tick();
		} finally {
			// The page may have moved to another study meanwhile.
			if (owner === from) saidFor = shown;
			else said = null;
			settling = false;
		}
	}

	function closed() {
		// A browser closes a dialog on a second Escape, whatever the page says: until the answer is
		// there, the question stays.
		if (sending) return void dialog?.showModal();
		const gone = changed(refusal?.code) ? refusal : null;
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
			// Another member decided meanwhile, or the feed changed (the split is now in use): the
			// page shows what is.
			if (changed(refused.code)) await attempt(read);
			return;
		}
		dialog?.close();
		if (!rejected) return;
		await sayAndRead(t('split-rejected', splitNames(split)));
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
		{#if split.in_use}
			<!-- No longer listed, and the stored figures rest on it: rejecting it would bring back
			     highs and lows on the old shares beside restated earnings. It waits until a member
			     can keep it (story 8; lead, 2026-12-20). The server refuses a rejection too. -->
			<span>{t('split-in-use')}</span>
		{:else if changes && split.state !== 'announced'}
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
				disabled={sending || changed(refusal?.code)}
				onclick={reject}>{t('split-reject')}</button
			>
		</div>
	</dialog>
{/if}
