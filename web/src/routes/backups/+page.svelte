<script lang="ts">
	import { onMount } from 'svelte';
	import {
		backupAddress,
		readBackups,
		Refusal,
		requestBackup,
		type BackupFile,
		type BackupState
	} from '#lib/commands.ts';
	import Form from '#lib/Form.svelte';
	import { session } from '#lib/session.svelte.ts';
	import { shortMoment, t } from '#lib/text.svelte.ts';

	let found = $state<BackupState | null>(null);
	let refusal = $state<Refusal | null>(null);
	/** Shown once this page's own backup has ended. */
	let made = $state('');
	/** The file of the backup that this page asked for, once made: its message links it
	 * (E04-REQ-119). */
	let madeFile = $state<BackupFile | null>(null);
	let open = true;
	/** The page follows a backup under way, whoever started it. */
	let following: Promise<void> | null = null;

	const FOLLOW_MS = 1000;
	/** Failed reads in a row before the page says why and asks less often. */
	const TRIES = 3;
	const SLOW_MS = 5000;

	async function take() {
		found = await readBackups();
		refusal = null;
	}

	async function read() {
		await take();
		startFollowing();
	}

	function startFollowing() {
		if (found?.running && !following) following = follow().finally(() => (following = null));
	}

	/**
	 * A backup may take longer than a request may wait: the page asks until it ends, also over a
	 * restart of the server.
	 */
	async function follow() {
		let failures = 0;
		while (open && found?.running) {
			await new Promise((done) => setTimeout(done, failures < TRIES ? FOLLOW_MS : SLOW_MS));
			if (!open) return;
			const failed = await session.attempt(take);
			failures = failed ? failures + 1 : 0;
			if (failures >= TRIES) refusal = failed;
		}
	}

	type Last = NonNullable<BackupState['last']>;
	const reasonOf = (last: Last) => (last.stopped ? t('backups-stopped') : (last.reason ?? ''));

	async function make() {
		made = '';
		madeFile = null;
		let started: string;
		try {
			started = (await requestBackup()).at;
		} catch (e) {
			// It may come from a backup under way: the page follows that one, and keeps this refusal.
			await session.attempt(read);
			throw e;
		}
		if (found) found.running = true;
		startFollowing();
		await following;
		if (!open) return;
		// The discriminator rule: the result is this run's only if it bears the moment of its start.
		const last = found?.last;
		if (last?.at !== started) {
			made = t('backups-result-unknown');
			return;
		}
		if (last.reason !== null) throw new Refusal('backup_failed', { reason: reasonOf(last) });
		made = t('backups-made');
		// The discriminator rule again: the file named after the moment of this backup, if listed.
		// Its name keeps the second, the moment of the backup its microseconds: `…T02:00:00Z`.
		const second = started.slice(0, 19);
		madeFile =
			found?.files.find((f) => f.kind === 'requested' && f.at.slice(0, 19) === second) ?? null;
	}

	onMount(() => {
		void (async () => {
			refusal = await session.attempt(read);
		})();
		return () => (open = false);
	});
</script>

<svelte:head><title>{t('backups-title')} · {t('app-name')}</title></svelte:head>

<h1 class="text-2xl font-semibold">{t('backups-title')}</h1>
<div role="alert">
	{#if refusal}
		<p class="mt-4 rounded bg-error-soft px-3 py-2 text-sm text-error">{refusal.text()}</p>
	{/if}
</div>

{#if found}
	<p class="mt-4 max-w-2xl">{t('backups-explanation')}</p>
	<p class="mt-2 max-w-2xl text-sm text-muted">{t('backups-private')}</p>
	<p class={['mt-6 font-medium wrap-anywhere', found.last?.reason && 'text-error']}>
		{#if !found.last}
			{t('backups-none')}
		{:else if found.last.reason !== null}
			{t('backups-last-failed', { date: shortMoment(found.last.at), reason: reasonOf(found.last) })}
		{:else}
			{t('backups-last-good', { date: shortMoment(found.last.at) })}
		{/if}
	</p>
	{#if found.running}
		<p class="mt-2" role="status">{t('backups-running')}</p>
	{/if}
	{#if found.folder_reason !== null}
		<p class="mt-2 text-error">{t('backups-folder-failed', { reason: found.folder_reason })}</p>
	{/if}
	<div class="mt-4">
		<Form
			action={t('backups-make')}
			working={t('button-backing-up')}
			reason={found.running ? t('button-reason-backup-running') : null}
			done={made}
			doneLink={madeFile ? madeLink : undefined}
			send={make}
		/>
	</div>
	<!-- E04-REQ-119 — the message of the backup made holds its download link. -->
	{#snippet madeLink()}
		{made}
		{#if madeFile}
			<a
				href={backupAddress(madeFile.name)}
				download={madeFile.name}
				class="text-primary underline"
				data-made-link>{t('backups-made-download')}</a
			>
		{/if}
	{/snippet}

	{#if found.files.length > 0}
		<ul class="mt-6 divide-y divide-line rounded-lg border border-line bg-white">
			{#each found.files as file (file.name)}
				<li class="flex flex-wrap items-center gap-x-4 gap-y-1 px-4 py-2">
					<span class="min-w-56">{shortMoment(file.at)}</span>
					<span class="mr-auto text-sm text-muted">{t(`backups-kind-${file.kind}`)}</span>
					<span class="text-sm text-muted">
						{t('backups-size', { size: Math.ceil(file.bytes / 1000) })}
					</span>
					<a
						href={backupAddress(file.name)}
						download={file.name}
						aria-label={t('backups-download-of', { date: shortMoment(file.at) })}
						class="text-sm text-primary underline">{t('backups-download')}</a
					>
				</li>
			{/each}
		</ul>
	{/if}
{/if}
