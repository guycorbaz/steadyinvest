<script lang="ts">
	import { onMount } from 'svelte';
	import Choice from '#lib/Choice.svelte';
	import * as server from '#lib/commands.ts';
	import Field from '#lib/Field.svelte';
	import Form from '#lib/Form.svelte';
	import { session } from '#lib/session.svelte.ts';
	import { t } from '#lib/text.svelte.ts';

	let members = $state<server.ListedMember[]>([]);
	let refusal = $state<server.Refusal | null>(null);
	/** Shown once: the server keeps no readable copy. */
	let given = $state<{ name: string; password: string } | null>(null);
	let name = $state('');
	let level = $state<server.AccessLevel>('read_only');

	const code = (l: server.AccessLevel) => l.replaceAll('_', '-');
	const button = 'rounded border border-field px-3 py-1 text-sm hover:bg-surface';

	async function read() {
		members = (await server.readMembers()).members;
	}

	/** Run a command on one account, then show the accounts as the server knows them. */
	async function change(member: server.ListedMember, work: () => Promise<void>) {
		given = null;
		refusal = await session.attempt(work);
		// An administrator may have lowered or closed their own account.
		if (!refusal && member.you) await session.read();
		refusal = (await session.attempt(read)) ?? refusal;
	}

	function reset(member: server.ListedMember) {
		if (!confirm(t('accounts-reset-question', { name: member.name }))) return;
		change(member, async () => {
			const answer = await server.resetPassword(member.id);
			given = { name: member.name, password: answer.temporary_password };
		});
	}

	function close(member: server.ListedMember) {
		if (!confirm(t('accounts-close-question', { name: member.name }))) return;
		change(member, () => server.closeMember(member.id));
	}

	function setLevel(member: server.ListedMember, list: HTMLSelectElement) {
		const chosen = list.value as server.AccessLevel;
		list.value = member.access_level; // until the server has accepted it
		change(member, () => server.saveAccessLevel(member.id, chosen));
	}

	async function create() {
		given = null;
		const answer = await server.createMember(name, level);
		given = { name: answer.name, password: answer.temporary_password };
		name = '';
		level = 'read_only';
		await read();
	}

	onMount(async () => {
		refusal = await session.attempt(read);
	});
</script>

<svelte:head><title>{t('accounts-title')} · {t('app-name')}</title></svelte:head>

<h1 class="text-2xl font-semibold">{t('accounts-title')}</h1>

<div role="alert">
	{#if refusal}
		<p class="mt-4 rounded bg-error-soft px-3 py-2 text-sm text-error">{refusal.text()}</p>
	{/if}
</div>
<div role="status">
	{#if given}
		<div class="mt-4 rounded border border-primary bg-white px-4 py-3">
			<p class="text-sm font-medium">{t('accounts-temporary', { name: given.name })}</p>
			<p class="my-1 font-mono text-lg select-all">{given.password}</p>
			<p class="text-sm">{t('accounts-temporary-once', { name: given.name })}</p>
		</div>
	{/if}
</div>

{#if members.length > 0}
	<ul class="mt-6 divide-y divide-line rounded-lg border border-line bg-white">
		{#each members as member (member.id)}
			<li class="flex flex-wrap items-center gap-3 px-4 py-3">
				<span class="mr-auto min-w-40 wrap-anywhere">
					{member.name}
					{#if member.you}<span class="text-sm text-muted">({t('accounts-you')})</span>{/if}
				</span>
				{#if member.closed}
					<span class="text-sm text-muted">{t('accounts-closed')}</span>
				{:else}
					<select
						aria-label={t('accounts-access-level-of', { name: member.name })}
						value={member.access_level}
						onchange={(event) => setLevel(member, event.currentTarget)}
						class="rounded border border-field bg-white px-2 py-1 text-sm"
					>
						{#each server.ACCESS_LEVELS as l (l)}
							<option value={l}>{t(`access-level-${code(l)}`)}</option>
						{/each}
					</select>
					{#if !member.you}
						<button
							type="button"
							aria-label={t('accounts-reset-of', { name: member.name })}
							onclick={() => reset(member)}
							class={button}>{t('accounts-reset')}</button
						>
					{/if}
					<button
						type="button"
						aria-label={t('accounts-close-of', { name: member.name })}
						onclick={() => close(member)}
						class={button}>{t('accounts-close')}</button
					>
				{/if}
			</li>
		{/each}
	</ul>

	<section class="mt-10 max-w-md space-y-4">
		<h2 class="text-xl font-semibold">{t('accounts-create-title')}</h2>
		<Form action={t('accounts-create')} send={create}>
			<Field label={t('name')} bind:value={name} autocomplete="off" autocapitalize="words" />
			<Choice
				label={t('accounts-access-level')}
				bind:value={level}
				options={server.ACCESS_LEVELS.map((l) => ({ value: l, text: t(`accounts-level-${code(l)}`) }))}
			/>
		</Form>
	</section>
{/if}
