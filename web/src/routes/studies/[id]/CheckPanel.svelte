<!-- E03-REQ-133 to 137 — the check panel: one suspicious figure at a time, its value in the
     member's number format with its source and date, why a check flags it, its place in the list
     and what to do. « Exact » sets ✓ and goes to the next one (on a missing figure it leaves the
     year out of the growth lines); « Correct » opens the typing of the figure in the table. The
     order and the count are those of the opening, so that « 2 of 3 » keeps its meaning while the
     figures are answered. -->
<script lang="ts">
	import Button from '#lib/Button.svelte';
	import type { FactCell, Study, Suspicious } from '#lib/commands.ts';
	import { kindName, suspiciousText } from '#lib/figures.ts';
	import { amount, shortMoment, t } from '#lib/text.svelte.ts';
	import { onMount, tick } from 'svelte';

	type Props = {
		study: Study;
		/** The lock holder may answer; a reader only reads. */
		editing: boolean;
		/** A choice is being saved: the buttons wait. */
		busy: boolean;
		exact: (item: Suspicious) => Promise<boolean>;
		correct: (item: Suspicious, cell: FactCell | null) => void;
		close: () => void;
	};
	let { study, editing, busy, exact, correct, close }: Props = $props();

	const key = (item: { figure: string; year: number }) => `${item.year}:${item.figure}`;
	/** The figures of the opening, in the order of the table. */
	let order = $state<string[]>([]);
	let current = $state<string | null>(null);
	/** What the panel said last, read once by a screen reader. */
	let said = $state('');
	let heading: HTMLHeadingElement | undefined = $state();
	let noneLeft: HTMLParagraphElement | undefined = $state();

	const pending = $derived(new Map(study.suspicious.map((s) => [key(s), s])));
	const item = $derived(current ? (pending.get(current) ?? null) : null);
	const cell = $derived(
		item ? (study.years.find((y) => y.year === item.year)?.cells[item.figure] ?? null) : null
	);
	/** The figure sent to « Correct », and its value then: still suspicious with another value,
	 * the panel says so (story 3.10 review). */
	let corrected = $state<{ key: string; exact: string | null } | null>(null);
	const still = $derived(
		corrected !== null &&
			corrected.key === current &&
			(cell?.exact ?? null) !== corrected.exact
	);
	const position = $derived(current ? order.indexOf(current) + 1 : 0);

	/** The next figure still suspicious after `from` in the order of the opening, then any other. */
	function next(from: string | null): string | null {
		const start = from ? order.indexOf(from) : -1;
		const after = order.slice(start + 1).find((k) => pending.has(k));
		const before = order.slice(0, Math.max(start, 0)).find((k) => pending.has(k));
		return after ?? before ?? study.suspicious.map(key).find((k) => !order.includes(k)) ?? null;
	}

	function say() {
		said = item
			? still
				? `${t('check-still')} ${suspiciousText(item.figure, item.year, item)}`
				: suspiciousText(item.figure, item.year, item)
			: t('check-none-left');
	}

	// A corrected value that a check still flags: said once.
	$effect(() => {
		if (still) say();
	});

	onMount(() => {
		order = study.suspicious.map(key);
		current = order[0] ?? null;
		say();
		void tick().then(() => heading?.focus());
	});

	// A figure answered elsewhere (Space in the table, a typed value): the panel moves on.
	$effect(() => {
		if (current && !pending.has(current)) {
			current = next(current);
			if (current && !order.includes(current)) order = [...order, current];
			say();
		}
	});

	async function chooseExact() {
		if (!item) return;
		const answered = current;
		if (await exact(item)) {
			current = next(answered);
			say();
			// The button goes with the figure: the focus moves to what follows, never to the page.
			await tick();
			if (!current) noneLeft?.focus();
		}
	}

	function keydown(e: KeyboardEvent) {
		if (e.key === 'Escape') {
			e.preventDefault();
			close();
		}
	}
</script>

<!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
<section
	id="check-panel"
	class="mt-3 max-w-prose rounded-lg border border-primary bg-white px-4 py-3"
	aria-labelledby="check-panel-title"
	onkeydown={keydown}
>
	<div class="flex flex-wrap items-start justify-between gap-2">
		<h2
			id="check-panel-title"
			class="font-semibold"
			tabindex="-1"
			aria-describedby={item ? 'check-panel-reason' : undefined}
			bind:this={heading}
		>
			{t('check-title')}
		</h2>
		{#if item}
			<p class="text-sm text-muted" data-position>
				{t('check-position', { position: String(position), total: String(order.length) })}
			</p>
		{/if}
	</div>
	<p class="sr-only" aria-live="polite">{said}</p>
	{#if item}
		<p id="check-panel-reason" class="mt-2 font-medium" data-reason>
			{suspiciousText(item.figure, item.year, item)}
		</p>
		{#if still}
			<p class="mt-1 text-sm" data-still>{t('check-still')}</p>
		{/if}
		<dl class="mt-2 grid grid-cols-[auto_1fr] gap-x-4 gap-y-1 text-sm">
			<dt class="text-muted">{t('study-details-title', { figure: kindName(item.figure), year: String(item.year) })}</dt>
			<dd data-value>
				{cell ? t('check-value', { value: amount(cell.value), currency: cell.currency }) : t('study-missing')}
			</dd>
			{#if cell}
				<dt class="text-muted">{t('study-details-source')}</dt>
				<dd>
					{t('check-source', {
						source: cell.source === 'typed' ? t('study-source-typed') : t('study-source-provider'),
						date: shortMoment(cell.at)
					})}
				</dd>
			{/if}
		</dl>
		<p class="mt-2 text-sm">{item.reason === 'missing' ? t('check-what-missing') : t('check-what')}</p>
		{#if editing}
			<div class="mt-3 flex flex-wrap items-center gap-2">
				<Button
					filled
					class="px-3 py-1"
					label={t('check-exact')}
					working={busy}
					workingLabel={t('study-saving')}
					onclick={chooseExact}
				/>
				<Button
					class="px-3 py-1"
					label={t('check-correct')}
					reason={busy ? t('button-reason-updating') : null}
					onclick={() => {
						if (!item) return;
						corrected = { key: key(item), exact: cell?.exact ?? null };
						correct(item, cell);
					}}
				/>
				<Button class="px-3 py-1" label={t('check-close')} onclick={close} />
			</div>
		{/if}
	{:else}
		<p class="mt-2" tabindex="-1" data-none-left bind:this={noneLeft}>{t('check-none-left')}</p>
		<div class="mt-3">
			<Button class="px-3 py-1" label={t('check-close')} onclick={close} />
		</div>
	{/if}
</section>
