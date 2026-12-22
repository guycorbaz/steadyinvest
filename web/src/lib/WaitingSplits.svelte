<!-- E04-REQ-29, 32, 84, 85 — the splits of a security that a member has to decide, each with what
     it suspends, and those announced. The studies level confirms one here (or keeps one no longer
     listed), after a question that shows each per-share value before and after, or rejects one,
     after a question: nothing takes either back. The page keeps this component while its security
     is shown, so that an answer is always said, also when the last split has gone. -->
<script lang="ts">
	import { tick } from 'svelte';
	import Button from './Button.svelte';
	import * as server from './commands.ts';
	import { session } from './session.svelte.ts';
	import { amount, t } from './text.svelte.ts';
	import { perShareName, splitNames, splitRefusalText, splitText } from './verdict.ts';

	type Props = {
		splits: server.OpenSplit[];
		/** Read the page again: a split no longer waits. */
		read: () => Promise<void>;
		/** Run a command of the page; a refusal comes back. */
		attempt?: (work: () => Promise<void>) => Promise<server.Refusal | null>;
		/** What the splits belong to, such as the study: a message never outlives it. */
		owner?: string;
		/** Open the review of the new data of the study shown (`split_review_first`); elsewhere, the
		 * question leads to the study. */
		review?: () => Promise<void>;
		/** The study of the security is archived: read only (E03-REQ-192), so nothing confirms. */
		archived?: boolean;
	};
	let {
		splits,
		read,
		attempt = (work) => session.attempt(work),
		owner = '',
		review,
		archived = false
	}: Props = $props();

	const changes = $derived(session.installation?.member?.access_level !== 'read_only');
	/** The question asked: a rejection, or a confirmation with what it does. */
	type Asking =
		| { kind: 'reject'; split: server.OpenSplit }
		| { kind: 'confirm'; split: server.OpenSplit; question: server.SplitQuestion };
	let asking = $state<Asking | null>(null);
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
		asking = { kind: 'reject', split };
	}

	/** E04-REQ-85 — the question of a confirmation reads first what it does. A refusal here (the
	 * split no longer waits, it is announced) is said in place of the question. */
	async function askConfirm(split: server.OpenSplit) {
		refusal = null;
		said = null;
		let question: server.SplitQuestion | null = null;
		const refused = await attempt(async () => {
			question = await server.readSplitQuestion(split.id);
		});
		if (refused) {
			if (changed(refused.code)) await attempt(read);
			await say(splitRefusalText(refused));
			return;
		}
		if (question) asking = { kind: 'confirm', split, question };
	}

	/** Refusals that mean the split shown is no longer the one asked about: read again, no
	 * second try. */
	const changed = (code: string | undefined) =>
		code === 'no_waiting_split' ||
		code === 'split_in_use' ||
		code === 'split_changed' ||
		code === 'split_beside_another' ||
		code === 'announced_split';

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
		if (gone) void say(splitRefusalText(gone));
	}

	async function decide() {
		const question = asking;
		if (!question || sending || changed(refusal?.code)) return;
		const split = question.split;
		sending = true;
		refusal = null;
		// A session that ended is no refusal, and decided nothing: only the answer says it is done.
		let done = false;
		const refused = await attempt(async () => {
			if (question.kind === 'reject') await server.rejectSplit(split.id);
			else await server.confirmSplit(split.id);
			done = true;
		});
		refusal = refused;
		sending = false;
		if (refused) {
			// Another member decided meanwhile, or the feed changed: the page shows what is.
			if (changed(refused.code)) await attempt(read);
			return;
		}
		dialog?.close();
		if (!done) return;
		const names = splitNames(split);
		const text =
			question.kind === 'reject'
				? t('split-rejected', names)
				: t(keeps(question.question) ? 'split-kept' : 'split-confirmed', names);
		await sayAndRead(text);
	}

	/** "Keep": an entry no longer listed whose figures rest on it already, so that nothing moves;
	 * one rule, the server's, for the line and its question (review of #335). */
	const keeps = (question: server.SplitQuestion) => question.keeps;
	const keepable = (split: server.OpenSplit) => split.keeps;

	/** The question closes and the review of the new data opens, with the focus on it. */
	async function toReview() {
		dialog?.close();
		await tick();
		await review?.();
	}

	/** What the confirmation does, in plain words; what rescales is read first. */
	function consequences(question: server.SplitQuestion): string[] {
		if (keeps(question)) return [t('split-keep-explanation')];
		if (!question.rescales) return [t('split-confirm-replaces')];
		const lines = question.listed ? [] : [t('split-confirm-unlisted')];
		lines.push(t('split-confirm-fetch'), t('split-confirm-explanation'));
		if (question.study === null) lines.push(t('split-confirm-no-study'));
		return lines;
	}

	const button = 'button px-3 py-1';
</script>

{#each splits as split (split.id)}
	<p class="flex flex-wrap items-center gap-x-3 gap-y-1 text-sm" data-split={split.state}>
		<span
			>{#if split.state !== 'announced'}<span aria-hidden="true">⚠</span>{/if}
			{splitText(split)}</span
		>
		{#if split.in_use}
			<!-- No longer listed, and the stored figures rest on it: rejecting it would bring back
			     highs and lows on the old shares beside restated earnings. It is kept, or waits
			     (lead, 2026-12-20). The server refuses a rejection too. -->
			<span>{t('split-in-use')}</span>
		{/if}
		{#if changes && split.state !== 'announced'}
			<!-- A phone reads: it decides nothing (E03-REQ-116). An archived study is read only:
			     the server refuses a confirmation, so none is offered (a rejection changes no study). -->
			{#if !archived}<button
				type="button"
				class="{button} max-sm:hidden"
				aria-label={t(keepable(split) ? 'split-keep-of' : 'split-confirm-of', splitNames(split))}
				onclick={() => askConfirm(split)}
				>{t(keepable(split) ? 'split-keep' : 'split-confirm')}</button
			>{/if}
			{#if !split.in_use}
				<button
					type="button"
					class="{button} max-sm:hidden"
					aria-label={t('split-reject-of', splitNames(split))}
					onclick={() => ask(split)}>{t('split-reject')}</button
				>
			{/if}
		{/if}
	</p>
{/each}
{#if said}
	<p bind:this={message} tabindex="-1" class="text-sm" data-split="said">{said}</p>
{/if}
{#if asking}
	{@const names = splitNames(asking.split)}
	<dialog
		bind:this={dialog}
		oncancel={(e) => sending && e.preventDefault()}
		onclose={closed}
		aria-labelledby="{id}-title"
		aria-describedby="{id}-text"
		data-split="question"
		class="m-auto max-w-md rounded-lg border border-line bg-white p-4 text-left text-sm whitespace-normal backdrop:bg-black/30"
	>
		{#if asking.kind === 'reject'}
			<p id="{id}-title" class="font-semibold">{t('split-reject-title', names)}</p>
			<div id="{id}-text" class="mt-2 space-y-2">
				<p>{t('split-reject-explanation')}</p>
				<p>{t('split-reject-final')}</p>
			</div>
		{:else}
			{@const question = asking.question}
			<p id="{id}-title" class="font-semibold">
				{t(keeps(question) ? 'split-keep-title' : 'split-confirm-title', names)}
			</p>
			<div id="{id}-text" class="mt-2 space-y-2">
				{#each consequences(question) as line (line)}<p>{line}</p>{/each}
				<p>{t(keeps(question) ? 'split-keep-final' : 'split-confirm-final')}</p>
			</div>
			{#if question.values.length > 0}
				<!-- E04-REQ-85 — each per-share value before and after, in the member's format. -->
				<table class="mt-3 w-full text-left" data-split="values">
					<caption class="sr-only">{t('split-values', names)}</caption>
					<thead class="border-b border-line">
						<tr>
							<th scope="col" class="py-1 pr-2">{t('split-value')}</th>
							<th scope="col" class="py-1 pr-2 text-right">{t('split-before')}</th>
							<th scope="col" class="py-1 text-right">{t('split-after')}</th>
						</tr>
					</thead>
					<tbody class="divide-y divide-line">
						{#each question.values as value (`${value.name} ${value.year}`)}
							<tr>
								<th scope="row" class="py-1 pr-2 font-normal">{perShareName(value)}</th>
								<td class="py-1 pr-2 text-right tabular-nums">{amount(value.before)}</td>
								<td class="py-1 text-right tabular-nums">{amount(value.after)}</td>
							</tr>
						{/each}
					</tbody>
				</table>
			{/if}
		{/if}
		<p class="mt-3" aria-live="polite">
			{#if sending && asking.kind === 'confirm' && asking.question.rescales}{t(
					'split-confirm-fetching'
				)}{/if}
		</p>
		<div role="alert">
			{#if refusal}
				<p class="mt-3 rounded bg-error-soft px-3 py-2 text-error">{splitRefusalText(refusal)}</p>
				{#if refusal.code === 'split_review_first'}
					<!-- Review of #335 — the way to what blocks the confirmation. -->
					{#if review}
						<button type="button" class="{button} mt-2" onclick={toReview}
							>{t('split-review-new-data')}</button
						>
					{:else if asking.split.study}
						<a class="mt-2 inline-block underline" href="/studies/{asking.split.study}"
							>{t('split-review-new-data')}</a
						>
					{/if}
				{/if}
			{/if}
		</div>
		<div class="mt-4 flex flex-wrap items-center justify-end gap-2">
			<!-- Each inactive one says why beside it (E04-REQ-111); the decision says that it works. -->
			<Button
				class={button}
				label={t('study-end-cancel')}
				reason={sending ? t('button-reason-wait') : null}
				onclick={() => dialog?.close()}
			/>
			<Button
				class={button}
				label={asking.kind === 'reject'
					? t('split-reject')
					: t(keeps(asking.question) ? 'split-keep' : 'split-confirm')}
				working={sending}
				workingLabel={t('button-working')}
				reason={changed(refusal?.code) ? t('button-reason-split-changed') : null}
				onclick={decide}
			/>
		</div>
	</dialog>
{/if}
