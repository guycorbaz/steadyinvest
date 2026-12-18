<!-- E03-REQ-106 to 111 — the notes of a study. A member of the studies level adds one without the
     lock; a note shows its author and its date and is never edited. "Correct" writes a new note
     that names the earlier one; a concern stays beside the verdict until it is withdrawn, and a
     withdrawal is said in text. A note is plain text: it is shown as text, never read as HTML. -->
<script lang="ts">
	import * as server from '#lib/commands.ts';
	import { asRefusal } from '#lib/session.svelte.ts';
	import { shortMoment, t } from '#lib/text.svelte.ts';

	type Props = {
		study: string;
		notes: server.Note[];
		/** The reader's level may add a note (the studies level and above). */
		write: boolean;
		/** The notes as the server gave them back after a change. */
		onnotes: (notes: server.Note[]) => void;
	};
	let { study, notes, write, onnotes }: Props = $props();

	let text = $state('');
	let concern = $state(false);
	/** The note being corrected: its text starts the field. */
	let correcting = $state<server.Note | null>(null);
	let sending = $state(false);
	let refusal = $state<server.Refusal | null>(null);
	let done = $state<string | null>(null);

	const byId = $derived(new Map(notes.map((n) => [n.id, n])));

	async function run(work: () => Promise<{ notes: server.Note[] }>, said: string) {
		sending = true;
		refusal = null;
		done = null;
		try {
			const answer = await work();
			onnotes(answer.notes);
			done = said;
			return true;
		} catch (e) {
			refusal = asRefusal(e);
			return false;
		} finally {
			sending = false;
		}
	}

	async function submit(e: SubmitEvent) {
		e.preventDefault();
		const corrects = correcting?.id ?? null;
		const said = corrects ? t('notes-corrected') : t('notes-added');
		if (await run(() => server.addNote(study, text, concern, corrects), said)) {
			text = '';
			concern = false;
			correcting = null;
		}
	}

	function correct(note: server.Note) {
		correcting = note;
		text = note.text;
		concern = note.concern && note.withdrawal === null;
		done = null;
		document.getElementById('note-text')?.focus();
	}

	function cancel() {
		correcting = null;
		text = '';
		concern = false;
	}

	function withdraw(note: server.Note) {
		void run(() => server.withdrawConcern(study, note.id), t('notes-withdrawn'));
	}

	function withdrawalText(note: server.Note): string {
		const w = note.withdrawal!;
		return w.for_closed_account
			? t('notes-withdrawn-closed', { name: w.by, date: shortMoment(w.at), author: note.author })
			: t('notes-withdrawn-by', { name: w.by, date: shortMoment(w.at) });
	}
</script>

<section class="mt-6 rounded-lg border border-line bg-white px-4 py-3" aria-labelledby="notes-title">
	<h2 id="notes-title" class="text-lg font-semibold">{t('notes-title')}</h2>
	{#if notes.length === 0}
		<p class="mt-2 text-sm text-muted">{t('notes-none')}</p>
	{:else}
		<ol class="mt-2 flex flex-col gap-3 text-sm">
			{#each notes as note (note.id)}
				<li id="note-{note.id}" class="rounded border border-line px-3 py-2" data-note>
					<p class="flex flex-wrap items-center gap-x-2 text-muted">
						<span class="font-semibold text-ink">{note.author}</span>
						<span>{shortMoment(note.at)}</span>
						{#if note.concern}
							<span class="rounded border-2 border-ink px-1 font-semibold text-ink">
								{t('notes-concern')}
							</span>
						{/if}
					</p>
					{#if note.corrects}
						{@const earlier = byId.get(note.corrects)}
						<p class="text-muted">
							<a class="underline underline-offset-4" href="#note-{note.corrects}">
								{earlier
									? t('notes-corrects', { name: earlier.author, date: shortMoment(earlier.at) })
									: t('notes-corrects-unknown')}
							</a>
						</p>
					{/if}
					<!-- Plain text: Svelte writes it as text, never as HTML. -->
					<p class="mt-1 whitespace-pre-wrap break-words">{note.text}</p>
					{#if note.corrected_by}
						<p class="mt-1 text-muted">
							<a class="underline underline-offset-4" href="#note-{note.corrected_by}">
								{t('notes-corrected-by')}
							</a>
						</p>
					{/if}
					{#if note.withdrawal}
						<p class="mt-1">{withdrawalText(note)}</p>
					{/if}
					{#if note.can_correct || note.can_withdraw}
						<div class="mt-2 flex flex-wrap gap-2">
							{#if note.can_correct}
								<button
									type="button"
									onclick={() => correct(note)}
									disabled={sending}
									aria-label={t('notes-correct-of', { date: shortMoment(note.at) })}
									class="rounded border border-field min-h-6 px-2 max-sm:min-h-8 hover:bg-surface disabled:opacity-60"
								>
									{t('notes-correct')}
								</button>
							{/if}
							{#if note.can_withdraw}
								<button
									type="button"
									onclick={() => withdraw(note)}
									disabled={sending}
									aria-label={t('notes-withdraw-of', {
										name: note.author,
										date: shortMoment(note.at)
									})}
									class="rounded border border-field min-h-6 px-2 max-sm:min-h-8 hover:bg-surface disabled:opacity-60"
								>
									{t('notes-withdraw')}
								</button>
							{/if}
						</div>
					{/if}
				</li>
			{/each}
		</ol>
	{/if}

	<div role="alert">
		{#if refusal}
			<p class="mt-3 rounded bg-error-soft px-3 py-2 text-sm text-error">{refusal.text()}</p>
		{/if}
	</div>
	<div role="status">
		{#if done}<p class="mt-3 text-sm">{done}</p>{/if}
	</div>

	{#if write}
		<form class="mt-3 flex flex-col gap-2 text-sm" onsubmit={submit}>
			{#if correcting}
				<p>{t('notes-correcting', { date: shortMoment(correcting.at) })}</p>
			{/if}
			<label for="note-text">{t('notes-new')}</label>
			<!-- The browser counts UTF-16 units, the server characters (E03-REQ-106, NOTE_MAX): a
			     character beyond the Basic Multilingual Plane counts twice here, so the browser is the
			     stricter of the two on purpose, and the server never refuses what it lets through. -->
			<textarea
				id="note-text"
				bind:value={text}
				maxlength="4000"
				required
				class="h-24 w-full rounded border border-field px-2 py-1"
			></textarea>
			<label class="flex min-h-6 items-center gap-2 max-sm:min-h-8">
				<input
					type="checkbox"
					bind:checked={concern}
					aria-describedby="concern-hint"
					class="size-4 max-sm:size-5"
				/>
				<span>{t('notes-mark-concern')}</span>
			</label>
			<p id="concern-hint" class="text-muted">{t('notes-concern-hint')}</p>
			<div class="flex flex-wrap gap-2">
				<button
					type="submit"
					disabled={sending}
					class="rounded bg-primary px-3 py-1 text-white hover:opacity-90 disabled:opacity-60"
				>
					{correcting ? t('notes-save-correction') : t('notes-add')}
				</button>
				{#if correcting}
					<button
						type="button"
						onclick={cancel}
						class="rounded border border-field px-3 py-1 hover:bg-surface"
					>
						{t('notes-cancel')}
					</button>
				{/if}
			</div>
		</form>
	{/if}
</section>
