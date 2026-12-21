<!-- Epic 7, story 1 — the keys of the agents: an administrator creates one, tied to a member, reads
     its value once, sees what it asked, and revokes it. -->
<script lang="ts">
	import { onMount } from 'svelte';
	import Button from '#lib/Button.svelte';
	import Choice from '#lib/Choice.svelte';
	import * as server from '#lib/commands.ts';
	import Field from '#lib/Field.svelte';
	import Form from '#lib/Form.svelte';
	import { session } from '#lib/session.svelte.ts';
	import { shortMoment, t } from '#lib/text.svelte.ts';

	let found = $state<server.AgentKeys | null>(null);
	let members = $state<server.ListedMember[]>([]);
	let refusal = $state<server.Refusal | null>(null);
	/** What the last command did. The value of a key is there once: the server keeps no copy. */
	let done = $state<{ text: string; value?: string } | null>(null);
	let revoking = $state('');
	let name = $state('');
	let member = $state('');

	/** The server sends that many at most. */
	const SHOWN = 50;
	const level = (l: server.AccessLevel) => t(`access-level-${l.replaceAll('_', '-')}`);
	const focus = (box: HTMLElement) => box.focus();

	async function read() {
		const [keys, listed] = await Promise.all([server.readAgentKeys(), server.readMembers()]);
		found = keys;
		members = listed.members.filter((m) => !m.closed);
	}

	async function create() {
		done = null;
		refusal = null;
		const made = await server.createAgentKey(name, member);
		done = { text: t('agent-keys-created', { name: made.name }), value: made.value };
		name = '';
		member = '';
		// The key exists: a list that cannot be read again must not hide its value.
		refusal = await session.attempt(read);
	}

	async function revoke(key: server.AgentKey) {
		if (!confirm(t('agent-keys-revoke-question', { name: key.name }))) return;
		done = null;
		revoking = key.id;
		refusal = await session.attempt(async () => {
			await server.revokeAgentKey(key.id);
			done = { text: t('agent-keys-revoked-now', { name: key.name }) };
		});
		revoking = '';
		if (session.installation?.member) refusal = (await session.attempt(read)) ?? refusal;
	}

	onMount(async () => {
		refusal = await session.attempt(read);
	});
</script>

<svelte:head><title>{t('agent-keys-title')} · {t('app-name')}</title></svelte:head>

{#snippet log(requests: server.AgentRequest[])}
	<table class="mt-2 w-full text-left text-sm">
		<thead class="border-b border-line">
			<tr>
				<th scope="col" class="py-1 pr-3">{t('agent-keys-moment')}</th>
				<th scope="col" class="py-1 pr-3">{t('agent-keys-function')}</th>
				<th scope="col" class="py-1">{t('agent-keys-answer')}</th>
			</tr>
		</thead>
		<tbody class="divide-y divide-line align-top">
			{#each requests as request, i (i)}
				<tr data-request>
					<td class="py-1 pr-3">{shortMoment(request.at)}</td>
					<td class="py-1 pr-3 wrap-break-word">
						{#if request.function}<span class="font-mono">{request.function}</span>
						{:else}{t('agent-keys-no-function')}{/if}
					</td>
					<td class="py-1 wrap-anywhere">
						{request.refusal === null
							? t('agent-keys-served', { status: request.status })
							: t('agent-keys-refused', { status: request.status, code: request.refusal })}
					</td>
				</tr>
			{/each}
		</tbody>
	</table>
{/snippet}

<h1 class="text-2xl font-semibold">{t('agent-keys-title')}</h1>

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
				{#if done.value}
					<p class="my-2 font-mono wrap-anywhere select-all" data-key-value>{done.value}</p>
					<p>{t('agent-keys-once')}</p>
				{/if}
			</div>
		{/key}
	{/if}
</div>

{#if found}
	<p class="mt-4 max-w-2xl">{t('agent-keys-explanation')}</p>
	<p class="mt-2 max-w-2xl text-sm text-muted">{t('agent-keys-clear')}</p>

	{#if found.keys.length === 0}
		<p class="mt-6">{t('agent-keys-none')}</p>
	{:else}
		<ul class="mt-6 divide-y divide-line rounded-lg border border-line bg-white">
			{#each found.keys as key (key.id)}
				<li class="px-4 py-3" data-key={key.name}>
					<div class="flex flex-wrap items-center gap-x-3 gap-y-1">
						<h2 class="font-medium wrap-anywhere">{key.name}</h2>
						<span class="mr-auto text-sm text-muted" data-state>
							{key.revoked ? t('agent-keys-revoked') : t('agent-keys-active')}
						</span>
						{#if !key.revoked}
							<Button
								label={t('agent-keys-revoke')}
								ariaLabel={t('agent-keys-revoke-of', { name: key.name })}
								working={revoking === key.id}
								workingLabel={t('button-working')}
								onclick={() => revoke(key)}
								class="px-3 py-1 text-sm"
							/>
						{/if}
					</div>
					<dl class="mt-2 grid grid-cols-1 gap-x-6 gap-y-1 text-sm sm:grid-cols-3">
						<div>
							<dt class="text-muted">{t('agent-keys-member')}</dt>
							<dd class="wrap-anywhere">
								{t('agent-keys-member-level', { name: key.member, level: level(key.access_level) })}
							</dd>
						</div>
						<div>
							<dt class="text-muted">{t('agent-keys-creation')}</dt>
							<dd class="wrap-anywhere">
								{t('agent-keys-moment-by', {
									date: shortMoment(key.created_at),
									name: key.created_by
								})}
							</dd>
						</div>
						<div>
							<dt class="text-muted">{t('agent-keys-last-use')}</dt>
							<dd>
								{key.last_used_at ? shortMoment(key.last_used_at) : t('agent-keys-never')}
							</dd>
						</div>
						{#if key.revoked}
							<div>
								<dt class="text-muted">{t('agent-keys-revocation')}</dt>
								<dd class="wrap-anywhere">
									{t('agent-keys-moment-by', {
										date: shortMoment(key.revoked.at),
										name: key.revoked.by
									})}
								</dd>
							</div>
						{/if}
					</dl>
					<!-- An active key that is refused all the same says why (E07-REQ-10). -->
					{#if !key.revoked && key.member_closed}
						<p class="mt-2 text-sm text-error">{t('agent-keys-member-closed')}</p>
					{:else if !key.revoked && key.password_temporary}
						<p class="mt-2 text-sm text-error">{t('agent-keys-member-temporary')}</p>
					{/if}
					{#if key.requests.length > 0}
						<details class="mt-2">
							<summary
								class="w-fit cursor-pointer text-sm text-primary"
								aria-label={t('agent-keys-requests-of', { name: key.name, max: SHOWN })}
								>{t('agent-keys-requests', { max: SHOWN })}</summary
							>
							{@render log(key.requests)}
						</details>
					{/if}
				</li>
			{/each}
		</ul>
	{/if}

	<section class="mt-10 max-w-md space-y-4">
		<h2 class="text-xl font-semibold">{t('agent-keys-create-title')}</h2>
		<Form
			action={t('agent-keys-create')}
			reason={member === '' ? t('agent-keys-choose-member') : null}
			send={create}
		>
			<Field
				label={t('agent-keys-name')}
				hint={t('agent-keys-name-hint')}
				bind:value={name}
				autocomplete="off"
			/>
			<Choice
				label={t('agent-keys-member')}
				bind:value={member}
				options={[
					{ value: '', text: t('agent-keys-choose-member') },
					...members.map((m) => ({
						value: m.id,
						text: t('agent-keys-member-level', { name: m.name, level: level(m.access_level) })
					}))
				]}
			/>
		</Form>
	</section>

	{#if found.unknown_requests.length > 0}
		<section class="mt-10" aria-labelledby="unknown">
			<h2 id="unknown" class="text-xl font-semibold">{t('agent-keys-unknown-title')}</h2>
			<p class="mt-2 max-w-2xl">{t('agent-keys-unknown-explanation')}</p>
			<details class="mt-2" data-unknown>
				<summary
					class="w-fit cursor-pointer text-sm text-primary"
					aria-label={t('agent-keys-unknown-requests', { max: SHOWN })}
					>{t('agent-keys-requests', { max: SHOWN })}</summary
				>
				{@render log(found.unknown_requests)}
			</details>
		</section>
	{/if}
{/if}
