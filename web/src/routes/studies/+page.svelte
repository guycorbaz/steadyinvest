<!-- E03-REQ-20 — the studies: state, the date and validator of the latest validation, who edits
     now, the number of notes (corrections included). E04-REQ-68 — a mark beside the state of a
     study with new data waiting. Story 3.13 (E03-REQ-170 to 186) — the latest validation read by
     the server at the latest known price: zone, position in the forecast range, upside/downside,
     judged EPS growth and projected total return, with the date of that price; a stale price says
     so in words and by a clock, never by a row colour. Every column sorts by its header; the list
     orders the server's values and calculates none. E03-REQ-193 — archived studies are left out
     unless « Show archived » is ticked, a choice kept for the browser session; each then says
     « Archived on » with its date in its state column. -->
<script lang="ts">
	import { replaceState } from '$app/navigation';
	import { page } from '$app/state';
	import { onMount } from 'svelte';
	import Button from '#lib/Button.svelte';
	import Help from '#lib/Help.svelte';
	import RangeBar from '#lib/RangeBar.svelte';
	import StaleClock from '#lib/StaleClock.svelte';
	import * as server from '#lib/commands.ts';
	import { session } from '#lib/session.svelte.ts';
	import {
		ARCHIVED_KEY,
		nextSort,
		readSort,
		SORT_KEY,
		sorted,
		type Column,
		type Sort
	} from '#lib/studies.ts';
	import { amount, language, momentDay, shortDay, t } from '#lib/text.svelte.ts';
	import { ratioText, zoneNowText } from '#lib/verdict.ts';

	/** E03-REQ-213 — the study just deleted on its page, read once: the list says so. */
	const deleted = page.state.deleted ?? null;
	let studies = $state<server.StudyLine[] | null>(null);
	let refusal = $state<server.Refusal | null>(null);
	let sort = $state<Sort>(readSort(null));
	/** E03-REQ-193 — the archived studies are shown too. */
	let showArchived = $state(false);
	const changes = $derived(session.installation?.member?.access_level !== 'read_only');

	function stateOf(line: server.StudyLine): string {
		const state = stateOnly(line);
		const archived = archivedText(line);
		return archived ? `${state} · ${archived}` : state;
	}

	function stateOnly(line: server.StudyLine): string {
		if (line.state === null) return t('study-none');
		if (line.state === 'validated') return t('study-state-validated');
		if (line.state === 'changed') return t('study-state-changed');
		return t('study-state-draft');
	}

	const name = (line: server.StudyLine) => line.company_name ?? line.symbol;

	/** The text a line sorts by in a text column. */
	function text(line: server.StudyLine, column: Column): string {
		if (column === 'ticker') return line.symbol;
		if (column === 'state') return stateOf(line);
		return name(line);
	}

	const shown = $derived((studies ?? []).filter((line) => showArchived || !line.archived));
	const lines = $derived(sorted(shown, sort, language(), text));

	function chooseArchived() {
		// Kept for the browser session, as the sort is (E03-REQ-179).
		sessionStorage.setItem(ARCHIVED_KEY, JSON.stringify(showArchived));
	}

	/** « Archived on » with its day, in words, never by colour alone (E03-REQ-193). */
	const archivedText = (line: server.StudyLine) =>
		line.archived ? t('studies-archived-on', { date: momentDay(line.archived.at) }) : null;

	function choose(column: Column) {
		sort = nextSort(sort, column);
		// E03-REQ-179 — kept for the browser session.
		sessionStorage.setItem(SORT_KEY, JSON.stringify(sort));
	}

	/** The zone, « provisional » beside it when the price is stale or a split waits. */
	const zoneText = (line: server.StudyLine) =>
		line.zone
			? zoneNowText(line.zone, line.provisional ?? false, line.split_waiting ?? false)
			: t('study-none');

	const percent = (value: string | null) => (value === null ? t('study-none') : `${amount(value)} %`);

	function priceDate(line: server.StudyLine): string {
		if (!line.price_date) return t('study-none');
		const date = shortDay(line.price_date);
		return line.price_stale ? t('studies-price-date-stale', { date }) : date;
	}

	/** The words of the clock of a stale price: with « provisional zone » for a validated study. */
	function staleText(line: server.StudyLine): string {
		const date = shortDay(line.price_date ?? '');
		return t(line.zone ? 'studies-stale-price-zone' : 'studies-stale-price', { date });
	}

	function validatedText(line: server.StudyLine): string {
		return line.validated_at
			? t('studies-validated-on', { date: momentDay(line.validated_at), name: line.validated_by ?? '' })
			: t('study-none');
	}

	onMount(async () => {
		// Said once: back to this page through the history, the message does not come again.
		if (deleted) replaceState('', {});
		sort = readSort(sessionStorage.getItem(SORT_KEY));
		showArchived = sessionStorage.getItem(ARCHIVED_KEY) === 'true';
		refusal = await session.attempt(async () => {
			studies = (await server.readStudies()).studies;
		});
	});

	/** The columns of the table: the header's words, its help when it has one, and whether it holds
	 * numbers, which stand at the right of their column, their header too. */
	const columns = $derived<{ column: Column; label: string; help?: string; numeric?: boolean }[]>([
		{ column: 'company', label: t('studies-company') },
		{ column: 'zone', label: t('studies-zone'), help: 'help-studies-zone' },
		{ column: 'range', label: t('studies-range'), help: 'help-studies-range' },
		{ column: 'ratio', label: t('studies-ratio'), help: 'help-studies-ratio', numeric: true },
		{ column: 'return', label: t('studies-return'), help: 'help-studies-return', numeric: true },
		{ column: 'eps_growth', label: t('studies-eps-growth'), help: 'help-studies-eps-growth', numeric: true },
		{ column: 'price_date', label: t('studies-price-date'), help: 'help-studies-price-date' },
		{ column: 'ticker', label: t('studies-ticker') },
		{ column: 'state', label: t('studies-state') },
		{ column: 'validated', label: t('studies-validated') },
		{ column: 'editor', label: t('studies-editor'), help: 'help-studies-editor' },
		{ column: 'notes', label: t('studies-notes'), numeric: true }
	]);
</script>

<svelte:head><title>{t('studies-title')} · {t('app-name')}</title></svelte:head>

<!-- The mark of new data, in words beside the state, never by colour alone; in the table, below it,
     so that a narrow column wraps the state and the mark each in its own lines. -->
{#snippet waiting(line: server.StudyLine, below = false)}
	{#if line.new_data}
		<span
			class={[
				'rounded border border-primary px-1.5 text-xs text-primary',
				below ? 'mt-1 block w-fit' : 'ml-2'
			]}
			data-new-data
		>
			{t('study-new-data-mark')}
		</span>
	{/if}
	<!-- E01-REQ-40 — read again under the current method, its range moved: to review. -->
	{#if line.to_review}
		<span
			class={[
				'rounded border border-ink px-1.5 text-xs font-semibold',
				below ? 'mt-1 block w-fit' : 'ml-2'
			]}
			data-reread-to-review
		>
			{t('study-reread-mark')}
		</span>
	{/if}
{/snippet}

<!-- Below the forecast low price, the row says in a frame that the forecast is to be reviewed: such
     a study keeps its place in every order, and may well stand first (NAIC Handbook, p. 52). -->
{#snippet zone(line: server.StudyLine)}
	{#if line.zone === 'forecast_to_review'}
		<span class="inline-block rounded border-2 border-ink px-1.5 font-semibold" data-to-review
			>{zoneText(line)}</span
		>
	{:else}{zoneText(line)}{/if}
{/snippet}

<!-- The state, and « Archived on » on a line of its own, in words (E03-REQ-193). -->
{#snippet stateCell(line: server.StudyLine)}
	{stateOnly(line)}{#if line.archived}<span class="block font-medium" data-archived>{archivedText(line)}</span>{/if}
{/snippet}

{#snippet company(line: server.StudyLine)}
	{#if line.price_stale && line.price_date}<StaleClock text={staleText(line)} />{/if}<a
		href="/studies/{line.id}"
		class="font-medium text-primary underline-offset-4 hover:underline">{name(line)}</a
	>
{/snippet}

<div class="flex flex-wrap items-center justify-between gap-4">
	<h1 class="text-2xl font-semibold">{t('studies-title')}</h1>
	<!-- E03-REQ-165 — the glossary explains every term of a study. -->
	<a href="/glossary" class="mr-auto text-sm underline underline-offset-4" data-glossary>{t('glossary-link')}</a>
	{#if changes}
		<!-- A phone reads and adds notes; a study is created on a wider screen (UX review, item 4). -->
		<a
			href="/studies/new"
			class="button-filled px-4 py-2 font-medium max-sm:hidden"
		>
			{t('studies-new')}
		</a>
	{/if}
</div>
<p role="status" class="empty:hidden">
	{#if deleted}<span class="mt-4 block rounded border border-line bg-white px-3 py-2 text-sm" data-deleted
			>{t('studies-deleted', { symbol: deleted })}</span
		>{/if}
</p>
<div role="alert">
	{#if refusal}
		<p class="mt-4 rounded bg-error-soft px-3 py-2 text-sm text-error">{refusal.text()}</p>
	{/if}
</div>

{#if studies}
	{#if studies.some((line) => line.archived)}
		<!-- E03-REQ-193 — the archived studies, on request; the help says what archiving keeps. -->
		<p class="mt-6 flex items-center gap-2 text-sm">
			<label class="flex min-h-6 items-center gap-2">
				<input type="checkbox" class="size-4" bind:checked={showArchived} onchange={chooseArchived} data-show-archived />
				{t('studies-show-archived')}
			</label>
			<Help label={t('studies-show-archived')} key="help-show-archived" />
		</p>
	{/if}
	{#if studies.length === 0}
		<p class="mt-8">{t('studies-empty')}</p>
	{:else if lines.length === 0}
		<p class="mt-8" data-all-archived>{t('studies-all-archived')}</p>
	{:else}
		<!-- Below 640 px, each study is a card: no column is cut (UX review, item 3). The cards
		     follow the order of the table. -->
		<ul class="mt-6 space-y-3 sm:hidden" aria-label={t('studies-title')}>
			{#each lines as line (line.id)}
				<li class="rounded-lg border border-line bg-white px-4 py-3 text-sm" data-card>
					{@render company(line)}
					<span class="text-muted">· {line.symbol}</span>
					<dl class="mt-2 grid grid-cols-[auto_1fr] gap-x-3 gap-y-1">
						<dt class="text-muted">{t('studies-zone')}</dt>
						<dd>{@render zone(line)}</dd>
						<dt class="text-muted">{t('studies-range')}</dt>
						<dd><RangeBar compact range={line.range} position={line.zone} provisional={line.provisional ?? false} /></dd>
						<dt class="text-muted">{t('studies-ratio')}</dt>
						<dd>{line.ratio ? ratioText(line.ratio) : t('study-none')}</dd>
						<dt class="text-muted">{t('studies-return')}</dt>
						<dd class="tabular-nums">{percent(line.return)}</dd>
						<dt class="text-muted">{t('studies-eps-growth')}</dt>
						<dd class="tabular-nums">{percent(line.eps_growth)}</dd>
						<dt class="text-muted">{t('studies-price-date')}</dt>
						<dd>{priceDate(line)}</dd>
						<dt class="text-muted">{t('studies-state')}</dt>
						<dd>{@render stateCell(line)}{@render waiting(line)}</dd>
						<dt class="text-muted">{t('studies-validated')}</dt>
						<dd>{validatedText(line)}</dd>
						{#if line.editor}
							<dt class="text-muted">{t('studies-editor')}</dt>
							<dd>{line.editor}</dd>
						{/if}
						<dt class="text-muted">{t('studies-notes')}</dt>
						<dd class="tabular-nums">{line.notes}</dd>
					</dl>
				</li>
			{/each}
		</ul>
		<!-- Wider than the page from 1024 px on, as the working area of a study, so that every column
		     stands in view at 1280 px; narrower, the table scrolls beside the company, which stays. -->
		<div
			class="mt-8 scroll-pl-44 overflow-x-auto max-sm:hidden lg:mx-[min(0px,calc(50%_-_min(44rem,50vw_-_1.5rem)))]"
			data-studies-table
		>
			<table class="w-full rounded-lg border border-line bg-white text-left text-sm">
				<thead class="border-b border-line">
					<tr>
						<!-- E03-REQ-176 — a sort button inside each header (the shared Button), and
						     `aria-sort` on the header in force. Its words wrap, after a « / » too, so that
						     the twelve columns hold at 1280 px. Every header has two rows, its button above
						     a row for its help and the arrow of the order in force, empty when it has
						     neither: the buttons stand on one line, the helps on the next, the edges of both
						     on the text of the cells below, at the left or, for a number, at the right. The
						     arrow stands in that row, at that edge, and never in the button: the room it
						     needs there would widen the table past 1280 px, and the words would move. -->
						{#each columns as c (c.column)}
							<th
								scope="col"
								class={[
									'py-2 align-bottom',
									// A date after a number at the right: a wider gap keeps them apart.
									c.column === 'price_date' ? 'pr-1.5 pl-3' : 'px-1.5',
									c.numeric && 'text-right',
									c.column === 'company' && 'sticky left-0 z-10 bg-white'
								]}
								aria-sort={sort.column === c.column ? sort.direction : 'none'}
								data-column={c.column}
							>
								<span class={['flex flex-col gap-1', c.numeric ? 'items-end' : 'items-start']}>
									<Button
										class="px-1.5 py-0.5 font-semibold {c.numeric ? 'text-right' : 'text-left'}"
										label={c.label.replace('/', '/\u200b')}
										ariaLabel={c.label}
										onclick={() => choose(c.column)}
									/>
									<span
										class={[
											'flex h-6 items-center gap-1 [&_[data-help]]:ml-0!',
											c.numeric && 'flex-row-reverse'
										]}
										data-help-row
									>
										{#if sort.column === c.column}<span
												class="px-1 text-sm text-primary"
												aria-hidden="true"
												data-sort-arrow>{sort.direction === 'ascending' ? '▲' : '▼'}</span
											>{/if}
										{#if c.help}<Help label={c.label} key={c.help} />{/if}
									</span>
								</span>
							</th>
						{/each}
					</tr>
				</thead>
				<tbody class="divide-y divide-line">
					{#each lines as line (line.id)}
						<tr>
							<!-- The open tooltip of the clock goes over the sticky cells of the next rows. -->
							<th
								scope="row"
								class="sticky left-0 z-10 min-w-36 bg-white px-1.5 py-2 font-normal has-[[data-stale-tip]:not([hidden])]:z-20"
								>{@render company(line)}</th
							>
							<td class="px-1.5 py-2">{@render zone(line)}</td>
							<td class="px-1.5 py-2">
								<RangeBar compact range={line.range} position={line.zone} provisional={line.provisional ?? false} />
							</td>
							<td class="px-1.5 py-2 text-right tabular-nums">{line.ratio ? ratioText(line.ratio) : t('study-none')}</td>
							<td class="px-1.5 py-2 text-right whitespace-nowrap tabular-nums">{percent(line.return)}</td>
							<td class="px-1.5 py-2 text-right whitespace-nowrap tabular-nums">{percent(line.eps_growth)}</td>
							<td class="py-2 pr-1.5 pl-3">{priceDate(line)}</td>
							<td class="px-1.5 py-2 whitespace-nowrap">{line.symbol}</td>
							<td class="px-1.5 py-2">{@render stateCell(line)}{@render waiting(line, true)}</td>
							<td class="px-1.5 py-2">{validatedText(line)}</td>
							<td class="px-1.5 py-2">{line.editor ?? t('study-none')}</td>
							<td class="px-1.5 py-2 text-right tabular-nums">{line.notes}</td>
						</tr>
					{/each}
				</tbody>
			</table>
		</div>
	{/if}
{/if}
