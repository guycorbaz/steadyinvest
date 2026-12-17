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
	/** What the last command did. A temporary password is there once: the server keeps no copy. */
	let done = $state<{ text: string; password?: string; hint?: string } | null>(null);
	/** Levels chosen and not yet saved: arrow keys alone change nothing. */
	let chosen = $state<Record<string, server.AccessLevel>>({});
	let name = $state('');
	let level = $state<server.AccessLevel>('read_only');

	const code = (l: server.AccessLevel) => l.replaceAll('_', '-');
	const button = 'rounded border border-field px-3 py-1 text-sm hover:bg-surface';
	// The control that was used may be gone, or far below: go on from the result.
	const focus = (box: HTMLElement) => box.focus();

	async function read() {
		members = [];
		members = (await server.readMembers()).members;
	}

	function temporary(name: string, password: string) {
		done = {
			text: t('accounts-temporary', { name }),
			password,
			hint: t('accounts-temporary-once', { name })
		};
	}

	/** Run a command, then show the accounts as the server knows them. */
	async function change(work: () => Promise<void>) {
		done = null;
		refusal = await session.attempt(work);
		// After closing one's own account, the sign-in page is there.
		if (session.installation?.member) refusal = (await session.attempt(read)) ?? refusal;
	}

	function reset({ id, name }: server.ListedMember) {
		if (!confirm(t('accounts-reset-question', { name }))) return;
		change(async () => temporary(name, (await server.resetPassword(id)).temporary_password));
	}

	function close({ id, name, you }: server.ListedMember) {
		if (!confirm(t('accounts-close-question', { name }))) return;
		change(async () => {
			await server.closeMember(id);
			if (you) {
				session.ended = new server.Refusal('own_account_closed');
				await session.read();
			}
			done = { text: t('accounts-closed-now', { name }) };
		});
	}

	function saveLevel({ id, name, you }: server.ListedMember, level: server.AccessLevel) {
		if (you && !confirm(t('accounts-level-own-question'))) return;
		delete chosen[id];
		change(async () => {
			await server.saveAccessLevel(id, level);
			if (you) await session.read();
			done = { text: t('accounts-level-saved', { name, level: t(`access-level-${code(level)}`) }) };
		});
	}

	async function create() {
		done = null;
		const answer = await server.createMember(name, level);
		temporary(answer.name, answer.temporary_password);
		name = '';
		level = 'read_only';
		members = (await server.readMembers()).members;
	}

	onMount(async () => {
		refusal = await session.attempt(read);
	});
</script>

<svelte:head><title>{t('accounts-title')} · {t('app-name')}</title></svelte:head>

<h1 class="text-2xl font-semibold">{t('accounts-title')}</h1>

<div role="alert">
	{#if refusal}
		{#key refusal}
			<p
				tabindex="-1"
				{@attach focus}
				class="mt-4 rounded bg-error-soft px-3 py-2 text-sm text-error"
			>
				{refusal.text()}
			</p>
		{/key}
	{/if}
</div>
<div role="status">
	{#if done}
		{#key done}
			<div
				tabindex="-1"
				{@attach focus}
				class="mt-4 rounded border border-primary bg-white px-4 py-3 text-sm"
			>
				<p class="font-medium">{done.text}</p>
				{#if done.password}<p class="my-1 font-mono text-lg select-all">{done.password}</p>{/if}
				{#if done.hint}<p>{done.hint}</p>{/if}
			</div>
		{/key}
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
						bind:value={
							() => chosen[member.id] ?? member.access_level, (l) => (chosen[member.id] = l)
						}
						class="rounded border border-field bg-white px-2 py-1 text-sm"
					>
						{#each server.ACCESS_LEVELS as l (l)}
							<option value={l}>{t(`access-level-${code(l)}`)}</option>
						{/each}
					</select>
					{#if (chosen[member.id] ?? member.access_level) !== member.access_level}
						<button
							type="button"
							aria-label={t('accounts-level-save-of', { name: member.name })}
							onclick={() => saveLevel(member, chosen[member.id]!)}
							class={button}>{t('accounts-level-save')}</button
						>
					{/if}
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
