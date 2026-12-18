<script lang="ts">
	import { onMount } from 'svelte';
	import {
		backupAddress,
		readBackups,
		Refusal,
		requestBackup,
		type BackupState
	} from '#lib/commands.ts';
	import Form from '#lib/Form.svelte';
	import { session } from '#lib/session.svelte.ts';
	import { shortMoment, t } from '#lib/text.svelte.ts';

	let found = $state<BackupState | null>(null);
	let refusal = $state<Refusal | null>(null);
	/** Shown once this page's own backup is written; empty when its result is not known. */
	let made = $state('');
	let open = true;

	const FOLLOW_MS = 1000;
	const pause = () => new Promise((done) => setTimeout(done, FOLLOW_MS));

	async function read() {
		found = await readBackups();
	}

	/** A backup may take longer than a request may wait: the page asks until it ends. */
	async function follow() {
		while (open && found?.running) {
			await pause();
			if (open) await read();
		}
	}

	async function make() {
		made = '';
		let started: string;
		try {
			started = (await requestBackup()).at;
		} finally {
			await read(); // a refusal may come from a backup under way
		}
		await follow();
		// The discriminator rule: the result is this run's only if it bears the moment of its start.
		// Another backup may have ended since; the line above then tells the truth, and this nothing.
		const last = found?.last;
		if (last?.at !== started) return;
		if (last.reason !== null) throw new Refusal('backup_failed', { reason: last.reason });
		made = t('backups-made');
	}

	onMount(() => {
		void (async () => {
			refusal = await session.attempt(async () => {
				await read();
				await follow();
			});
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
			{t('backups-last-failed', { date: shortMoment(found.last.at), reason: found.last.reason })}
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
	<div class="mt-4"><Form action={t('backups-make')} done={made} send={make} /></div>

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
