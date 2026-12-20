<!-- E04-REQ-29, 32 — the splits of a security that await a member, each with the suspension of the
     price alerts. The studies level rejects one here, after a question: nothing takes it back. -->
<script lang="ts">
	import * as server from './commands.ts';
	import { session } from './session.svelte.ts';
	import { shortDay, t } from './text.svelte.ts';

	type Props = {
		splits: server.WaitingSplit[];
		/** Once a split no longer waits: the page reads again, and says it when a rejection did it. */
		onrejected: (said: string | null) => Promise<void>;
		/** Run a command of the page; a refusal comes back. */
		attempt?: (work: () => Promise<void>) => Promise<server.Refusal | null>;
	};
	let { splits, onrejected, attempt = (work) => session.attempt(work) }: Props = $props();

	const changes = $derived(session.installation?.member?.access_level !== 'read_only');
	let asking = $state<server.WaitingSplit | null>(null);
	let dialog = $state<HTMLDialogElement | null>(null);
	let sending = $state(false);
	let refusal = $state<server.Refusal | null>(null);
	const id = $props.id();

	$effect(() => {
		if (asking && dialog && !dialog.open) dialog.showModal();
	});

	const names = (split: server.WaitingSplit) => ({
		ratio: split.ratio,
		date: shortDay(split.date),
		symbol: split.symbol
	});

	function closed() {
		asking = null;
		// Another member decided meanwhile, or the feed corrected the split.
		if (refusal?.code === 'no_waiting_split') void onrejected(null);
	}

	async function reject() {
		const split = asking;
		if (!split || sending) return;
		sending = true;
		// A session that ended is no refusal, and rejected nothing: only the answer says it is done.
		let rejected = false;
		refusal = await attempt(async () => {
			await server.rejectSplit(split.id);
			rejected = true;
		});
		sending = false;
		if (refusal) return;
		dialog?.close();
		if (rejected) await onrejected(t('split-rejected', names(split)));
	}

	const button =
		'rounded border border-field bg-white px-3 py-1 hover:bg-surface disabled:opacity-60';
</script>

{#each splits as split (split.id)}
	<p class="flex flex-wrap items-center gap-x-3 gap-y-1 text-sm" data-waiting-split>
		<span><span aria-hidden="true">⚠</span> {t('split-waiting', names(split))}</span>
		{#if changes}
			<!-- A phone reads: it decides nothing (E03-REQ-116). -->
			<button
				type="button"
				class="{button} max-sm:hidden"
				aria-label={t('split-reject-of', names(split))}
				onclick={() => {
					refusal = null;
					asking = split;
				}}>{t('split-reject')}</button
			>
		{/if}
	</p>
{/each}
{#if asking}
	<dialog
		bind:this={dialog}
		onclose={closed}
		aria-labelledby="{id}-title"
		aria-describedby="{id}-text"
		class="m-auto max-w-md rounded-lg border border-line bg-white p-4 text-left text-sm whitespace-normal backdrop:bg-black/30"
	>
		<p id="{id}-title" class="font-semibold">{t('split-reject-title', names(asking))}</p>
		<p id="{id}-text" class="mt-2">{t('split-reject-explanation')}</p>
		<div role="alert">
			{#if refusal}
				<p class="mt-3 rounded bg-error-soft px-3 py-2 text-error">{refusal.text()}</p>
			{/if}
		</div>
		<div class="mt-4 flex justify-end gap-2">
			<button type="button" class={button} onclick={() => dialog?.close()}>{t('study-end-cancel')}</button>
			<button type="button" class={button} disabled={sending} onclick={reject}>{t('split-reject')}</button>
		</div>
	</dialog>
{/if}
