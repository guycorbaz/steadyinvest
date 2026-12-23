<!-- E03-REQ-113 to 115 — the history of a study: each revision, note and withdrawn concern, newest
     first, with who, when and what. A revision opens for reading, with its verdict; there, the lock
     holder copies an earlier judgment into its field, where it waits to be confirmed like a typed
     one (INV-1: nothing is saved by the copy). -->
<script lang="ts">
	import { tick, untrack } from 'svelte';
	import * as server from '#lib/commands.ts';
	import { editable } from '#lib/decimal.ts';
	import { asRefusal } from '#lib/session.svelte.ts';
	import { amount, shortMoment, t } from '#lib/text.svelte.ts';
	import VerdictBar from './VerdictBar.svelte';
	import { splitNames } from '#lib/verdict.ts';

	type Props = {
		study: string;
		/** This tab holds the lock: "Copy this value" is offered. */
		editing: boolean;
		/** The decimal separator of the reader, for a copied value. */
		decimal: '.' | ',';
		judgmentName: (field: server.JudgmentField) => string;
		startName: (start: server.ProjectionStart) => string;
		figureName: (kind: string) => string;
		optionName: (letter: server.ForecastLowOption) => string;
		/** Put a value in the field of a judgment, unsaved. */
		copy: (field: server.DecimalJudgment | 'rationale', text: string) => void;
		/** Changes with each revision, note or withdrawal that the page learns of. */
		mark: string;
	};
	let { study, editing, decimal, judgmentName, startName, figureName, optionName, copy, mark }: Props =
		$props();

	let open = $state(false);
	let items = $state<server.HistoryItem[] | null>(null);
	/** What the list shows (UX review 2026-12-18, item 10). */
	type Filter = 'all' | 'judgments' | 'notes' | 'validations';
	const FILTERS: Filter[] = ['all', 'judgments', 'notes', 'validations'];
	let filter = $state<Filter>('all');
	/** The groups of checks that the reader opened, by the key of their first line. */
	let expanded = $state<string[]>([]);
	let refusal = $state<server.Refusal | null>(null);
	let revision = $state<server.Study | null>(null);

	// Another study: nothing of the one before stays.
	$effect(() => {
		void study;
		open = false;
		items = null;
		revision = null;
		refusal = null;
		filter = 'all';
		expanded = [];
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
		// The revision opens below a list that may be long: the focus and the view go to it.
		await tick();
		const title = document.getElementById('revision-title');
		title?.focus({ preventScroll: true });
		title?.scrollIntoView({ block: 'start' });
	}

	/** What a revision changed, and the agent whose proposed value its author accepted (epic 7,
	 * story 5): the change stays the member's. */
	function what(item: server.HistoryItem): string {
		const change = changed(item);
		return item.type === 'revision' && item.proposed_by
			? t('history-proposed-by', { what: change, name: item.proposed_by })
			: change;
	}

	/** What a revision changed, from its codes. */
	function changed(item: server.HistoryItem): string {
		if (item.type === 'note') {
			if (item.corrects) return t('history-correction');
			return item.concern ? t('history-concern') : t('history-note');
		}
		if (item.type === 'withdrawal') return t('history-withdrawal', { author: item.author });
		// E01-REQ-38, 41 — a validation read again under a later method, and its confirmation.
		if (item.type === 'rereading' && item.skipped)
			return t('history-reread-skipped', {
				method: item.method_version,
				reason: t(`history-reread-skipped-${item.skipped.replaceAll('_', '-')}`)
			});
		if (item.type === 'rereading')
			return t(item.range_moved ? 'history-reread-moved' : 'history-reread-unchanged', {
				method: item.method_version
			});
		if (item.type === 'rereading_confirmed')
			return t('history-reread-confirmed', { method: item.method_version });
		// E03-REQ-194, 198 — an archiving with its reason; a bringing back, by hand or by a buy.
		if (item.type === 'archive') {
			if (item.archived)
				return item.reason ? t('history-archived-because', { reason: item.reason }) : t('history-archived');
			return item.entry == null
				? t('history-brought-back')
				: t('history-brought-back-by-entry', { number: item.entry });
		}
		switch (item.kind) {
			case 'created':
				return t('history-created');
			case 'validation':
				return t('history-validation');
			case 'undo':
				return t('history-undo', { number: item.undoes ?? 0 });
			case 'split': {
				// E04-REQ-99 — `split:<date>:<new>:<old>:<factor new>:<factor old>`.
				const [, date = '', n = '', o = ''] = (item.target ?? '').split(':');
				return t('history-split', splitNames({ date, new_shares: n, old_shares: o }));
			}
		}
		const [kind = '', a = '', b = ''] = (item.target ?? '').split(':');
		switch (kind) {
			case 'judgment':
				return t('history-judgment', { judgment: judgmentName(a as server.JudgmentField) });
			case 'forecast_low_option':
			case 'excluded_years':
			case 'projection_start':
			case 'rationale':
				return t('history-judgment', { judgment: judgmentName(kind) });
			case 'accept':
				return t('history-accept', { judgment: judgmentName(a as server.JudgmentField) });
			case 'fact':
				return t('history-figure', { figure: figureName(a), year: b ?? '' });
			// E04-REQ-83 — the review of new data: each line applied or declined, each judgment
			// confirmed.
			case 'apply':
				return t('history-apply', { figure: figureName(a), year: b ?? '' });
			case 'decline':
				return t('history-decline', { figure: figureName(a), year: b ?? '' });
			case 'confirm':
				return t('history-confirm', { judgment: judgmentName(a as server.JudgmentField) });
			case 'tag':
				return t('history-check', { figure: figureName(a), year: b ?? '' });
			case 'price':
				return t('history-price');
			default:
				return t('history-entry');
		}
	}

	const who = (item: server.HistoryItem) =>
		item.type === 'rereading'
			? t('history-by-application')
			: item.type === 'withdrawal' || item.type === 'archive' || item.type === 'rereading_confirmed'
				? item.by
				: item.author;
	const isCheck = (item: server.HistoryItem) =>
		item.type === 'revision' && item.kind === 'entry' && (item.target ?? '').startsWith('tag:');
	const isValidation = (item: server.HistoryItem) =>
		(item.type === 'revision' && item.kind === 'validation') ||
		item.type === 'rereading' ||
		item.type === 'rereading_confirmed';

	/** Whether a line belongs to the chosen kind: judgments (typed or accepted), notes (with
	 * corrections and withdrawn concerns), validations. */
	function shows(item: server.HistoryItem, chosen: Filter): boolean {
		if (chosen === 'all') return true;
		if (chosen === 'notes') return item.type === 'note' || item.type === 'withdrawal';
		if (chosen === 'validations') return isValidation(item);
		// An undo keeps the target of what it undoes: the undo of a judgment is a judgment line.
		if (item.type !== 'revision' || (item.kind !== 'entry' && item.kind !== 'undo')) return false;
		const kind = (item.target ?? '').split(':')[0];
		return [
			'judgment',
			'forecast_low_option',
			'excluded_years',
			'projection_start',
			'rationale',
			'accept',
			'confirm'
		].includes(kind ?? '');
	}

	/** The lines shown, a run of two or more checks in a row by one member as one group. Keyed by
	 * the identity of the run's oldest line, never its position (checklist §2). */
	type Row =
		| { kind: 'line'; item: server.HistoryItem }
		| { kind: 'group'; key: string; author: string; items: server.HistoryItem[] };
	const rows = $derived.by((): Row[] => {
		const out: Row[] = [];
		for (const item of (items ?? []).filter((i) => shows(i, filter))) {
			const last = out.at(-1);
			if (isCheck(item) && last) {
				if (last.kind === 'group' && last.author === who(item)) {
					last.items.push(item);
					continue;
				}
				if (last.kind === 'line' && isCheck(last.item) && who(last.item) === who(item)) {
					out[out.length - 1] = {
						kind: 'group',
						key: key(last.item),
						author: who(item),
						items: [last.item, item]
					};
					continue;
				}
			}
			out.push({ kind: 'line', item });
		}
		// The oldest check of a run names it: a newer check joins the run without closing it.
		for (const row of out) if (row.kind === 'group') row.key = key(row.items.at(-1)!);
		return out;
	});

	function toggleGroup(group: string) {
		expanded = expanded.includes(group)
			? expanded.filter((g) => g !== group)
			: [...expanded, group];
	}

	function filterName(chosen: Filter): string {
		if (chosen === 'judgments') return t('history-filter-judgments');
		if (chosen === 'notes') return t('history-filter-notes');
		if (chosen === 'validations') return t('history-filter-validations');
		return t('history-filter-all');
	}
	const key = (item: server.HistoryItem) =>
		item.type === 'revision'
			? `r${item.number}`
			: item.type === 'archive'
				? `archive-${item.id}`
				: item.type === 'rereading' || item.type === 'rereading_confirmed'
					? `${item.type}-${item.revision}-${item.method_version}`
					: `${item.type}-${item.note}`;
</script>

{#snippet line(item: server.HistoryItem)}
	<!-- A validation stands out by its weight and its edge, never by colour alone. -->
	<!-- The edge is on the first cell: a table row draws no border of its own. -->
	<tr
		class="border-b border-line last:border-0 {isValidation(item) ? 'font-semibold' : ''}"
		data-validation={isValidation(item) ? '' : undefined}
	>
		<td
			class="px-2 py-1 whitespace-nowrap tabular-nums {isValidation(item)
				? 'border-l-4 border-l-ink'
				: ''}">{shortMoment(item.at)}</td
		>
		<td class="px-2 py-1">{who(item)}</td>
		<td class="px-2 py-1">{what(item)}</td>
		<td class="px-2 py-1">
			{#if item.type === 'revision'}
				<button
					type="button"
					class="button min-h-6 px-2 max-sm:min-h-8"
					onclick={() => openRevision(item.number)}
				>
					{t('history-open-revision', { number: item.number })}
				</button>
			{:else if item.type === 'note' || item.type === 'withdrawal'}
				<a class="underline underline-offset-4" href="#note-{item.note}">{t('history-see-note')}</a>
			{/if}
		</td>
	</tr>
{/snippet}

<section class="rounded-lg border border-line bg-white px-4 py-3" aria-labelledby="history-title">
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
			<!-- What the list shows: every change, or one kind (UX review 2026-12-18, item 10). -->
			<fieldset class="mt-2 flex flex-wrap items-center gap-x-4 gap-y-1 text-sm">
				<legend class="float-left mr-2 font-medium">{t('history-filter')}</legend>
				{#each FILTERS as chosen (chosen)}
					<label class="flex min-h-6 items-center gap-1">
						<input class="size-4" type="radio" name="history-filter" value={chosen} bind:group={filter} />
						{filterName(chosen)}
					</label>
				{/each}
			</fieldset>
			{#if rows.length === 0}
				<p class="mt-2 text-sm">{t('history-filter-none')}</p>
			{:else}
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
					{#each rows as row (row.kind === 'group' ? `g-${row.key}` : key(row.item))}
						{#if row.kind === 'line'}
							<tbody>
								{@render line(row.item)}
							</tbody>
						{:else}
							{@const shown = expanded.includes(row.key)}
							{@const newest = row.items[0]!}
							{@const oldest = row.items.at(-1)!}
							<tbody>
								<tr class="border-b border-line" data-group>
									<td class="px-2 py-1 whitespace-nowrap tabular-nums">
										{shortMoment(oldest.at)}{oldest.at.slice(0, 16) === newest.at.slice(0, 16)
											? ''
											: ` – ${shortMoment(newest.at)}`}
									</td>
									<td class="px-2 py-1">{row.author}</td>
									<td class="px-2 py-1">
										{t('history-checked', { name: row.author, count: row.items.length })}
									</td>
									<td class="px-2 py-1">
										<button
											type="button"
											class="button flex min-h-6 items-center gap-1 px-2 max-sm:min-h-8"
											aria-expanded={shown}
											aria-controls="history-group-{row.key}"
											aria-label={t('history-checked-show', {
												count: row.items.length,
												name: row.author
											})}
											onclick={() => toggleGroup(row.key)}
										>
											<span aria-hidden="true">{shown ? '▾' : '▸'}</span>
											{row.items.length}
										</button>
									</td>
								</tr>
							</tbody>
							<tbody id="history-group-{row.key}" hidden={!shown} class="bg-surface">
								{#each row.items as item (key(item))}
									{@render line(item)}
								{/each}
							</tbody>
						{/if}
					{/each}
				</table>
			{/if}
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
						class="button min-h-6 px-2 max-sm:min-h-8"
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
									class="button min-h-6 px-2 max-sm:min-h-8"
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
					<dt>{judgmentName('projection_start')}</dt>
					<dd class="col-span-2">{startName(old.judgment.projection_start)}</dd>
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
								class="button min-h-6 px-2 max-sm:min-h-8"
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
