<!-- E03-REQ-01, E03-REQ-02 — the key is typed here and never shown again. E04-REQ-01, 02, 11, 19
     and 20 — "Update now", the daily call budget and the log of the runs; E04-REQ-44 — the cause of
     a stop above it. E04-REQ-33 to 38 — the
     update time, the installation's time zone and the next scheduled run. E04-REQ-54, 55, 60 — the
     latest rate of each currency in use, the rates not updated and the sessions a run brought.
     E04-REQ-62 — the statements once a week or at every run. -->
<script lang="ts">
	import { onMount, tick } from 'svelte';
	import {
		readProvider,
		readRuns,
		readSchedule,
		Refusal,
		saveDailyBudget,
		saveProviderKey,
		saveRunPause,
		saveSchedule,
		saveStatementFrequency,
		startRun,
		type RunState,
		type Schedule
	} from '#lib/commands.ts';
	import Choice from '#lib/Choice.svelte';
	import Field from '#lib/Field.svelte';
	import Form from '#lib/Form.svelte';
	import { failedCount, failures, rateText, runLength, statementsFailedCount } from '#lib/runs.ts';
	import { session } from '#lib/session.svelte.ts';
	import { splitText } from '#lib/verdict.ts';
	import { amount, shortDay, shortMoment, t } from '#lib/text.svelte.ts';

	let refusal = $state<Refusal | null>(null);
	let keySaved = $state(false);
	/** Whether the first load read the key, the budget and the pause; a refresh fills them else. */
	let loaded = false;
	let key = $state('');
	let found = $state<RunState | null>(null);
	let budget = $state('');
	let pause = $state('');
	/** `weekly` or `daily`, as the field shows it. */
	let statements = $state('weekly');
	let schedule = $state<Schedule | null>(null);
	/** The fields of the schedule: shown while on, or once "Turn on" is chosen. */
	let scheduling = $state(false);
	let updateTime = $state('');
	let zone = $state('');
	/** The section of the schedule and its status: the focus goes there once it changes. */
	let scheduleSection = $state<HTMLElement | null>(null);
	let scheduleStatus = $state<HTMLElement | null>(null);
	/** The names of the zones that the browser knows, offered while typing. */
	const zones: string[] = Intl.supportedValuesOf?.('timeZone') ?? [];
	/** How the run that this page started has ended. */
	let made = $state('');
	let open = true;
	/** The page follows a run under way, whoever started it. */
	let following: Promise<void> | null = null;
	/** The run that this page started, until a read that left after its start has answered. */
	let expected: string | null = null;

	const FOLLOW_MS = 1000;
	/** A page left open shows a scheduled run that started, and the next one, within a minute. */
	const REFRESH_MS = 60_000;
	/** Failed reads in a row before the page says why and asks less often. */
	const TRIES = 3;
	const SLOW_MS = 5000;
	const count = (n: number) => amount(String(n));

	async function take() {
		// The list is cut at its length: such a read settles the run even without it.
		const settled = expected;
		found = await readRuns();
		if (expected === settled || found.runs.some((r) => r.id === expected)) expected = null;
		refusal = null;
	}

	async function read() {
		await take();
		startFollowing();
	}

	/** A read that left before the start of the expected run says nothing of it. */
	const underWay = () => found !== null && (found.running || expected !== null);

	function startFollowing() {
		if (underWay() && !following) following = follow().finally(() => (following = null));
	}

	/** The page asks until the run ends, also over a restart of the server. */
	async function follow() {
		let failures = 0;
		while (open && underWay()) {
			await new Promise((done) => setTimeout(done, failures < TRIES ? FOLLOW_MS : SLOW_MS));
			if (!open) return;
			const failed = await session.attempt(take);
			failures = failed ? failures + 1 : 0;
			if (failures >= TRIES) refusal = failed;
		}
	}

	async function save() {
		await saveProviderKey(key);
		key = '';
		keySaved = true;
	}

	async function savePause() {
		const saved = Number(pause);
		await saveRunPause(saved);
		if (found) found.run_pause = saved;
		await session.attempt(read);
	}

	/** The words of a group of failures: the split feed, the statements, or the prices. The end
	 * of the statements phase reads as one sentence, not as "Statements, statements…". */
	function failureId(one: { splits: boolean; statements: boolean; cause: string }): string {
		if (one.splits) return 'runs-failed-splits';
		if (one.statements && one.cause === 'statements_not_in_plan') return 'runs-failed-statements-plan';
		return one.statements ? 'runs-failed-statements' : 'runs-failed-with';
	}

	async function saveStatements() {
		const daily = statements === 'daily';
		await saveStatementFrequency(daily);
		if (found) found.statements_daily = daily;
		await session.attempt(read);
	}

	/** E04-REQ-101 — about how long a run lasts, in minutes from one minute on, rounded up as in
	 * the administrator manual. */
	function lengthText(state: RunState): string {
		const seconds = runLength(
			state.securities,
			state.run_pause,
			state.rates.length,
			state.statements_daily
		);
		const securities = count(state.securities);
		const length =
			seconds < 60
				? t('pause-length-seconds', { securities, seconds: count(seconds) })
				: t('pause-length-minutes', { securities, minutes: count(Math.ceil(seconds / 60)) });
		// A number, not text: the sentence takes its plural from it.
		const rates =
			state.rates.length === 0 ? '' : t('pause-length-rates', { currencies: state.rates.length });
		const statements = t(state.statements_daily ? 'pause-length-daily' : 'pause-length-weekly');
		return [length, rates, statements].filter((part) => part !== '').join(' ');
	}

	async function saveBudget() {
		const saved = Number(budget);
		await saveDailyBudget(saved);
		// Saved: a read that fails now changes nothing to that, and the next one shows the calls.
		if (found) found.budget = saved;
		await session.attempt(read);
	}

	/** Show the schedule as saved; the fields take its values, or the suggestion (E04-REQ-34). */
	function showSchedule(read: Schedule) {
		schedule = read;
		scheduling = read.time !== null;
		updateTime = read.time ?? read.suggested_time;
		zone = read.time !== null ? read.zone : read.suggested_zone;
	}

	/** The fields open on the suggested time and the zone in force; the focus goes to the first. */
	async function turnOn() {
		if (!schedule) return;
		scheduling = true;
		updateTime = schedule.suggested_time;
		zone = schedule.zone;
		await tick();
		scheduleSection?.querySelector('input')?.focus();
	}

	async function saveTheSchedule() {
		await saveSchedule(updateTime, zone);
		// Saved: a read that fails now changes nothing to that.
		await session.attempt(async () => showSchedule(await readSchedule()));
	}

	/** The fields go away with the button: the focus goes to the status, which says "Off". */
	async function turnOff() {
		if (!schedule) return;
		await saveSchedule(null, schedule.zone);
		await session.attempt(async () => showSchedule(await readSchedule()));
		await tick();
		scheduleStatus?.focus();
	}

	/** The key, the budget and the pause, once: their fields are then the administrator's. */
	async function loadFields() {
		keySaved = (await readProvider()).key_saved;
		budget = String(found?.budget ?? '');
		pause = String(found?.run_pause ?? '');
		statements = found?.statements_daily ? 'daily' : 'weekly';
		loaded = true;
	}

	/** Every minute, what may have changed with nobody on the page: a scheduled run that started or
	 * ended, and the next one. The fields being typed stay as they are. */
	async function refresh() {
		if (following) return;
		await read();
		if (!loaded) await loadFields();
		const fresh = await readSchedule();
		if (scheduling) schedule = fresh;
		else showSchedule(fresh);
	}

	async function update() {
		made = '';
		expected = null;
		let started: string;
		try {
			started = (await startRun()).id;
		} catch (e) {
			// It may come from a run under way: the page follows that one, and keeps this refusal.
			await session.attempt(read);
			throw e;
		}
		expected = started;
		if (found) found.running = true;
		while (open && underWay()) {
			startFollowing();
			await following;
		}
		if (!open) return;
		// The discriminator rule: the result is this run's only if it bears its identifier.
		const run = found?.runs.find((r) => r.id === started);
		if (!run) return;
		// Securities, rates and statements are counted apart (E04-REQ-55, 61).
		const rates = run.rates_failed.length;
		const statements = statementsFailedCount(run);
		const ended = run.stop
			? t('runs-stopped', { cause: cause(run.stop) })
			: t('runs-done', { updated: run.updated, failed: failedCount(run) });
		made = [
			ended,
			rates === 0 ? '' : t('runs-done-rates', { count: rates }),
			statements === 0 ? '' : t('runs-done-statements', { count: statements })
		]
			.filter((part) => part !== '')
			.join(' ');
	}

	const cause = (code: string) => t(`cause-${code.replaceAll('_', '-')}`);

	onMount(() => {
		void (async () => {
			refusal = await session.attempt(async () => {
				await read();
				await loadFields();
				showSchedule(await readSchedule());
			});
		})();
		const every = setInterval(() => void session.attempt(refresh), REFRESH_MS);
		return () => {
			open = false;
			clearInterval(every);
		};
	});
</script>

<svelte:head><title>{t('provider-title')} · {t('app-name')}</title></svelte:head>

<h1 class="text-2xl font-semibold">{t('provider-title')}</h1>
<div role="alert">
	{#if refusal}
		<p class="mt-4 rounded bg-error-soft px-3 py-2 text-sm text-error">{refusal.text()}</p>
	{/if}
</div>

{#if found}
	<section class="mt-4 max-w-md space-y-5">
		<p>{t('provider-explanation')}</p>
		<p class="font-medium">{keySaved ? t('provider-key-saved') : t('provider-key-none')}</p>
		<Form action={t('provider-save')} done={t('provider-saved')} send={save}>
			<Field
				label={t('provider-key')}
				hint={t('provider-key-hint')}
				bind:value={key}
				type="password"
				autocomplete="off"
				autocapitalize="none"
				spellcheck="false"
			/>
		</Form>
	</section>

	<section class="mt-10 max-w-md space-y-5" aria-labelledby="budget">
		<h2 id="budget" class="text-lg font-semibold">{t('budget-title')}</h2>
		<p class="font-medium">
			{t('budget-used', { used: count(found.calls_today), budget: count(found.budget) })}
		</p>
		{#if found.limit_reached}<p class="text-error">{t('budget-limit-reached')}</p>{/if}
		<Form action={t('budget-save')} done={t('budget-saved')} send={saveBudget}>
			<Field
				label={t('budget-label')}
				hint={t('budget-hint')}
				bind:value={budget}
				type="number"
				min="1"
				step="1"
			/>
		</Form>
	</section>

	<!-- E04-REQ-100, 101 — a run waits this long between two requests; a member's fetch keeps the
	     pause of the line and goes between two of them. -->
	<section class="mt-10 max-w-md space-y-5" aria-labelledby="pause">
		<h2 id="pause" class="text-lg font-semibold">{t('pause-title')}</h2>
		<p data-length>{lengthText(found)}</p>
		<Form action={t('pause-save')} done={t('pause-saved')} send={savePause}>
			<Field
				label={t('pause-label')}
				hint={t('pause-hint')}
				bind:value={pause}
				type="number"
				min="1"
				max="60"
				step="1"
			/>
		</Form>
	</section>

	<!-- E04-REQ-61, 62 — the statements of a security once a week, or at every run. -->
	<section class="mt-10 max-w-md space-y-5" aria-labelledby="statements">
		<h2 id="statements" class="text-lg font-semibold">{t('statements-title')}</h2>
		<p>{t('statements-explanation')}</p>
		<Form action={t('statements-save')} done={t('statements-saved')} send={saveStatements}>
			<Choice
				label={t('statements-label')}
				bind:value={statements}
				options={[
					{ value: 'weekly', text: t('statements-weekly') },
					{ value: 'daily', text: t('statements-daily') }
				]}
			/>
		</Form>
	</section>

	{#if schedule}
		<!-- E04-REQ-33 to 38 — off until an administrator saves a time; the next run is a day and a
		     time of the installation's zone, as the server counts them. -->
		<section
			bind:this={scheduleSection}
			class="mt-10 max-w-md space-y-5"
			aria-labelledby="schedule"
		>
			<h2 id="schedule" class="text-lg font-semibold">{t('schedule-title')}</h2>
			<div
				bind:this={scheduleStatus}
				role="status"
				tabindex="-1"
				class="space-y-1"
				data-schedule
			>
				{#if !schedule.zone_known}
					<p class="text-error" data-zone-unknown>
						{t('schedule-zone-unknown', { zone: schedule.zone })}
					</p>
				{/if}
				{#if schedule.time === null}
					<p class="font-medium">{t('schedule-off', { zone: schedule.zone })}</p>
				{:else}
					<p class="font-medium">
						{t('schedule-on', { time: schedule.time, zone: schedule.zone })}
					</p>
					{#if schedule.next}
						<p>
							{t('schedule-next', {
								date: shortDay(schedule.next.day),
								time: schedule.next.time
							})}
							{lengthText(found)}
						</p>
					{/if}
				{/if}
			</div>
			{#if scheduling}
				<Form action={t('schedule-save')} done={t('schedule-saved')} send={saveTheSchedule}>
					<Field
						label={t('schedule-time')}
						hint={t('schedule-time-hint')}
						bind:value={updateTime}
						type="time"
						step="60"
					/>
					<Field
						label={t('schedule-zone')}
						hint={t('schedule-zone-hint')}
						bind:value={zone}
						list="zones"
						autocomplete="off"
						autocapitalize="none"
						spellcheck="false"
					/>
					<datalist id="zones">
						{#each zones as name (name)}<option value={name}></option>{/each}
					</datalist>
				</Form>
				{#if schedule.time !== null}
					<Form action={t('schedule-turn-off')} send={turnOff} />
				{/if}
			{:else}
				<button
					type="button"
					class="rounded border border-field bg-white px-3 py-1 hover:bg-surface"
					onclick={turnOn}>{t('schedule-turn-on')}</button
				>
			{/if}
		</section>
	{/if}

	{#if found.open_splits.length > 0}
		<!-- E04-REQ-29 — a member decides on the study or the watchlist, where the link leads. -->
		<section class="mt-10" aria-labelledby="splits">
			<h2 id="splits" class="text-lg font-semibold">{t('splits-title')}</h2>
			<ul class="mt-2 space-y-1">
				{#each found.open_splits as split (split.id)}
					<li data-split={split.state}>
						<a
							class="font-medium text-primary underline-offset-4 hover:underline"
							href={split.study ? `/studies/${split.study}` : '/watchlist'}>{split.symbol}</a
						>
						{splitText(split)}
					</li>
				{/each}
			</ul>
		</section>
	{/if}

	<!-- E04-REQ-53, 54 — each currency in use other than CHF, with its latest rate and session; a
	     currency without a stored rate says so, never a zero. -->
	<section class="mt-10" aria-labelledby="rates">
		<h2 id="rates" class="text-lg font-semibold">{t('rates-title')}</h2>
		{#if found.rates.length === 0}
			<p class="mt-2">{t('rates-none')}</p>
		{:else}
			<table class="mt-2 rounded-lg border border-line bg-white text-left text-sm" data-rates>
				<thead class="border-b border-line">
					<tr>
						<th scope="col" class="px-3 py-2">{t('rates-currency')}</th>
						<th scope="col" class="px-3 py-2 text-right">{t('rates-rate')}</th>
						<th scope="col" class="px-3 py-2">{t('rates-session')}</th>
					</tr>
				</thead>
				<tbody class="divide-y divide-line">
					{#each found.rates as line (line.currency)}
						<tr data-rate={line.currency}>
							<th scope="row" class="px-3 py-2 font-medium">{line.currency}</th>
							{#if line.rate !== null && line.session !== null}
								<td class="px-3 py-2 text-right">{amount(rateText(line.rate))}</td>
								<td class="px-3 py-2 whitespace-nowrap">{shortDay(line.session)}</td>
							{:else}
								<td class="px-3 py-2" colspan="2">{t('rates-missing')}</td>
							{/if}
						</tr>
					{/each}
				</tbody>
			</table>
		{/if}
	</section>

	<section class="mt-10" aria-labelledby="runs">
		<h2 id="runs" class="text-lg font-semibold">{t('runs-title')}</h2>
		<p class="mt-2 max-w-2xl">{t('runs-explanation')}</p>
		<!-- Always there: a screen reader announces a change in a place that it knows already. -->
		<p class={{ 'mt-2': found.running }} role="status">{found.running ? t('runs-going') : ''}</p>
		<div class="mt-4"><Form action={t('runs-start')} done={made} send={update} /></div>
		<!-- E04-REQ-44 — the last update stopped before its end: its cause, above the log. The
		     region stays in the page, so that a stop is announced when it comes. -->
		<div role="status">
			{#if !found.running && found.runs[0]?.stop}
				<p class="mt-6 rounded bg-error-soft px-3 py-2 text-sm text-error" data-last-stop>
					{t('runs-last-stopped', { cause: cause(found.runs[0].stop) })}
				</p>
			{/if}
		</div>
		{#if found.runs.length === 0}
			<p class="mt-6">{t('runs-none')}</p>
		{:else}
			<!-- It scrolls sideways on a narrow screen, with the keys too. -->
			<!-- svelte-ignore a11y_no_noninteractive_tabindex -->
			<div class="mt-6 overflow-x-auto" role="region" aria-label={t('runs-log')} tabindex="0">
				<table class="w-full rounded-lg border border-line bg-white text-left text-sm">
					<thead class="border-b border-line">
						<tr>
							<th scope="col" class="px-3 py-2">{t('runs-start-time')}</th>
							<th scope="col" class="px-3 py-2">{t('runs-end-time')}</th>
							<th scope="col" class="px-3 py-2">{t('runs-kind')}</th>
							<th scope="col" class="px-3 py-2 text-right">{t('runs-updated')}</th>
							<th scope="col" class="px-3 py-2">{t('runs-failed')}</th>
							<th scope="col" class="px-3 py-2">{t('runs-sessions')}</th>
							<th scope="col" class="px-3 py-2 text-right">{t('runs-calls')}</th>
						</tr>
					</thead>
					<tbody class="divide-y divide-line align-top">
						{#each found.runs as run (run.id)}
							<tr>
								<td class="px-3 py-2 whitespace-nowrap">{shortMoment(run.started_at)}</td>
								<td class="px-3 py-2">
									{#if run.ended_at}
										<span class="whitespace-nowrap">{shortMoment(run.ended_at)}</span>
									{:else if !run.stop}
										{t('runs-under-way')}
									{:else}
										{t('runs-unknown')}
									{/if}
									{#if run.stop}
										<span class="block text-error">
											{t('runs-stopped', { cause: cause(run.stop) })}
										</span>
									{/if}
								</td>
								<td class="px-3 py-2">{t(`runs-kind-${run.kind}`)}</td>
								<td class="px-3 py-2 text-right">{count(run.updated)}</td>
								<td class="px-3 py-2">
									{#if run.failed.length === 0 && run.rates_failed.length === 0}
										{count(0)}
									{:else}
										<details>
											<!-- Securities, then the rates and the statements apart (E04-REQ-55, 61). -->
											<summary class="cursor-pointer">
												{count(failedCount(run))}
												{#if run.rates_failed.length > 0}
													{t('runs-failed-rates', { count: run.rates_failed.length })}
												{/if}
												{#if statementsFailedCount(run) > 0}
													{t('runs-failed-statements-count', { count: statementsFailedCount(run) })}
												{/if}
											</summary>
											<ul class="mt-1 space-y-1">
												{#each failures(run) as one (`${one.splits}:${one.statements}:${one.cause}`)}
													<li class="wrap-anywhere">
														{t(failureId(one), {
															cause: cause(one.cause),
															symbols: one.symbols.join(', ')
														})}
													</li>
												{/each}
												{#each run.rates_failed as one (one.currency)}
													<li class="wrap-anywhere" data-rate-failed={one.currency}>
														{t('runs-failed-rate', {
															currency: one.currency,
															cause: cause(one.cause)
														})}
													</li>
												{/each}
											</ul>
										</details>
									{/if}
								</td>
								<td class="px-3 py-2 whitespace-nowrap" data-sessions>
									{#if run.sessions && run.sessions.first === run.sessions.last}
										{shortDay(run.sessions.first)}
									{:else if run.sessions}
										{t('runs-sessions-range', {
											first: shortDay(run.sessions.first),
											last: shortDay(run.sessions.last)
										})}
									{:else}
										{t('runs-unknown')}
									{/if}
								</td>
								<td class="px-3 py-2 text-right">{count(run.calls)}</td>
							</tr>
						{/each}
					</tbody>
				</table>
			</div>
		{/if}
	</section>
{/if}
