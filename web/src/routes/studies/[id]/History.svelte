<!-- E03-REQ-113 to 115 — the history of a study: each revision, note and withdrawn concern, newest
     first, with who, when and what. A revision opens for reading, with its verdict; there, the lock
     holder copies an earlier judgment into its field, where it waits to be confirmed like a typed
     one (INV-1: nothing is saved by the copy). -->
<script lang="ts">
	import { untrack } from 'svelte';
	import * as server from '#lib/commands.ts';
	import { editable } from '#lib/decimal.ts';
	import { asRefusal } from '#lib/session.svelte.ts';
	import { amount, shortMoment, t } from '#lib/text.svelte.ts';
	import VerdictBar from './VerdictBar.svelte';

	type Props = {
		study: string;
		/** This tab holds the lock: "Copy this value" is offered. */
		editing: boolean;
		/** The decimal separator of the reader, for a copied value. */
		decimal: '.' | ',';
		judgmentName: (field: server.JudgmentField) => string;
		figureName: (kind: string) => string;
		optionName: (letter: server.ForecastLowOption) => string;
		/** Put a value in the field of a judgment, unsaved. */
		copy: (field: server.DecimalJudgment | 'rationale', text: string) => void;
		/** Changes with each revision, note or withdrawal that the page learns of. */
		mark: string;
	};
	let { study, editing, decimal, judgmentName, figureName, optionName, copy, mark }: Props =
		$props();

	let open = $state(false);
	let items = $state<server.HistoryItem[] | null>(null);
	let refusal = $state<server.Refusal | null>(null);
	let revision = $state<server.Study | null>(null);

	// Another study: nothing of the one before stays.
	$effect(() => {
		void study;
		open = false;
		items = null;
		revision = null;
		refusal = null;
	});

	// An open list follows what the page learns: its own entries, a note, "Show them".
	$effect(() => {
		void mark;
		untrack(() => {
			if (open) void load();
		});
	});

	async function load() {
		refusal = null;
		try {
			items = (await server.readHistory(study)).items;
		} catch (e) {
			// Absent, never empty: a failed read says so (checklist §1).
			items = null;
			refusal = asRefusal(e);
		}
	}

	async function toggle() {
		open = !open;
		if (open) await load();
		else revision = null;
	}

	async function openRevision(number: number) {
		refusal = null;
		try {
			revision = await server.readRevision(study, number);
		} catch (e) {
			refusal = asRefusal(e);
			return;
		}
		document.getElementById('revision-title')?.focus();
	}

	/** What a revision changed, from its codes. */
	function what(item: server.HistoryItem): string {
		if (item.type === 'note') {
			if (item.corrects) return t('history-correction');
			return item.concern ? t('history-concern') : t('history-note');
		}
		if (item.type === 'withdrawal') return t('history-withdrawal', { author: item.author });
		switch (item.kind) {
			case 'created':
				return t('history-created');
			case 'validation':
				return t('history-validation');
			case 'undo':
				return t('history-undo', { number: item.undoes ?? 0 });
		}
		const [kind = '', a = '', b = ''] = (item.target ?? '').split(':');
		switch (kind) {
			case 'judgment':
				return t('history-judgment', { judgment: judgmentName(a as server.JudgmentField) });
			case 'forecast_low_option':
			case 'excluded_years':
			case 'rationale':
				return t('history-judgment', { judgment: judgmentName(kind) });
			case 'accept':
				return t('history-accept', { judgment: judgmentName(a as server.JudgmentField) });
			case 'fact':
				return t('history-figure', { figure: figureName(a), year: b ?? '' });
			case 'tag':
				return t('history-check', { figure: figureName(a), year: b ?? '' });
			case 'price':
				return t('history-price');
			default:
				return t('history-entry');
		}
	}

	const who = (item: server.HistoryItem) => (item.type === 'withdrawal' ? item.by : item.author);
	const key = (item: server.HistoryItem) =>
		item.type === 'revision' ? `r${item.number}` : `${item.type}-${item.note}`;
</script>

<section class="mt-6 rounded-lg border border-line bg-white px-4 py-3" aria-labelledby="history-title">
	<h2 id="history-title" class="text-lg font-semibold">
		<button
			type="button"
			class="flex w-full items-center gap-2 text-left"
			aria-expanded={open}
			aria-controls="history-body"
			onclick={toggle}
		>
			<span aria-hidden="true" class="w-4 text-muted">{open ? '▾' : '▸'}</span>
			{t('history-title')}
		</button>
	</h2>
	<div id="history-body">
		<div role="alert">
			{#if refusal}
				<p class="mt-2 rounded bg-error-soft px-3 py-2 text-sm text-error">{refusal.text()}</p>
			{/if}
		</div>
		{#if open && items}
			<table class="mt-2 w-full text-left text-sm">
				<caption class="sr-only">{t('history-title')}</caption>
				<thead>
					<tr class="border-b border-line text-muted">
						<th scope="col" class="px-2 py-1 font-medium">{t('history-when')}</th>
						<th scope="col" class="px-2 py-1 font-medium">{t('history-who')}</th>
						<th scope="col" class="px-2 py-1 font-medium">{t('history-what')}</th>
						<th scope="col" class="px-2 py-1 font-medium"><span class="sr-only">{t('history-open')}</span></th>
					</tr>
				</thead>
				<tbody>
					{#each items as item (key(item))}
						<tr class="border-b border-line last:border-0">
							<td class="px-2 py-1 whitespace-nowrap tabular-nums">{shortMoment(item.at)}</td>
							<td class="px-2 py-1">{who(item)}</td>
							<td class="px-2 py-1">{what(item)}</td>
							<td class="px-2 py-1">
								{#if item.type === 'revision'}
									<button
										type="button"
										class="rounded border border-field px-2 hover:bg-surface"
										onclick={() => openRevision(item.number)}
									>
										{t('history-open-revision', { number: item.number })}
									</button>
								{:else}
									<a class="underline underline-offset-4" href="#note-{item.note}">{t('history-see-note')}</a>
								{/if}
							</td>
						</tr>
					{/each}
				</tbody>
			</table>
		{/if}
		{#if open && revision}
			{@const old = revision}
			<section
				class="mt-4 rounded border border-field bg-surface px-3 py-2 text-sm"
				aria-labelledby="revision-title"
			>
				<div class="flex items-start justify-between gap-4">
					<h3 id="revision-title" tabindex="-1" class="font-semibold">
						{t('history-revision-of', {
							number: old.revision.number,
							name: old.revision.author,
							date: shortMoment(old.revision.at)
						})}
					</h3>
					<button
						type="button"
						class="rounded border border-field bg-white px-2 hover:bg-surface"
						onclick={() => (revision = null)}
					>
						{t('study-details-close')}
					</button>
				</div>
				<p class="mt-1">{t('history-for-reading')}</p>
				<div class="mt-2">
					<VerdictBar
						study={old}
						label={t('history-verdict-of', { number: old.revision.number })}
					/>
				</div>
				<dl class="mt-3 grid grid-cols-[auto_1fr_auto] items-center gap-x-4 gap-y-1">
					{#each server.DECIMAL_JUDGMENTS as field (field)}
						{@const value = old.judgment.values[field]}
						<dt>{judgmentName(field)}</dt>
						<dd class="tabular-nums">{value == null ? t('study-none') : amount(value)}</dd>
						<dd>
							<!-- Nothing to copy from an unset value. -->
							{#if editing && value != null}
								<button
									type="button"
									class="rounded border border-field bg-white px-2 hover:bg-surface"
									aria-label={t('history-copy-of', { judgment: judgmentName(field) })}
									onclick={() => copy(field, editable(value, decimal))}
								>
									{t('history-copy')}
								</button>
							{/if}
						</dd>
					{/each}
					<dt>{judgmentName('forecast_low_option')}</dt>
					<dd class="col-span-2">{optionName(old.judgment.option)}</dd>
					<dt>{judgmentName('excluded_years')}</dt>
					<dd class="col-span-2">
						{old.judgment.excluded_years.length === 0
							? t('study-j-excluded-none')
							: old.judgment.excluded_years.join(', ')}
					</dd>
					<dt>{judgmentName('rationale')}</dt>
					<dd class="whitespace-pre-line">{old.judgment.rationale ?? t('study-none')}</dd>
					<dd>
						{#if editing && old.judgment.rationale != null}
							<button
								type="button"
								class="rounded border border-field bg-white px-2 hover:bg-surface"
								aria-label={t('history-copy-of', { judgment: judgmentName('rationale') })}
								onclick={() => copy('rationale', old.judgment.rationale ?? '')}
							>
								{t('history-copy')}
							</button>
						{/if}
					</dd>
				</dl>
			</section>
		{/if}
	</div>
</section>
