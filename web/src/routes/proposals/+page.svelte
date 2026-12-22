<!-- Epic 7, story 4 — the candidates that agents proposed, which every member reads and a member who
     works on studies accepts or rejects. The company name, the text and the links are the agent's:
     untrusted, they are shown as plain text, never as markup, under the label "Agent's text". -->
<script lang="ts">
	import { onMount } from 'svelte';
	import Button from '#lib/Button.svelte';
	import * as server from '#lib/commands.ts';
	import { session } from '#lib/session.svelte.ts';
	import { shortMoment, t } from '#lib/text.svelte.ts';

	let found = $state<server.Candidates | null>(null);
	let refusal = $state<server.Refusal | null>(null);
	/** What the last decision did, and whether it put a symbol on the watchlist. */
	let done = $state<{ text: string; listed: boolean } | null>(null);
	/** The proposal being decided, and by which button. */
	let deciding = $state<{ id: string; accept: boolean } | null>(null);

	const zone = Intl.DateTimeFormat().resolvedOptions().timeZone;
	const focus = (box: HTMLElement) => box.focus();
	/** Only a web address becomes a link; the server stores no other, and the page does not rely on
	 * it alone. */
	const web = (link: string) => /^https?:\/\//i.test(link);

	/** Why a button of this proposal cannot act now; `null` while it can. */
	const reason = (proposal: server.Candidate) =>
		!found?.may_decide
			? t('button-reason-read-only')
			: deciding?.id === proposal.id
				? t('button-reason-wait')
				: null;

	async function read() {
		found = await server.readProposals();
	}

	async function decide(proposal: server.Candidate, accept: boolean) {
		const symbol = proposal.symbol;
		const question = accept
			? proposal.listed
				? 'proposals-accept-listed-question'
				: 'proposals-accept-question'
			: 'proposals-reject-question';
		if (!confirm(t(question, { symbol }))) return;
		done = null;
		deciding = { id: proposal.id, accept };
		refusal = await session.attempt(async () => {
			if (accept) {
				const decided = await server.acceptProposal(proposal.id);
				const said = decided.listed_before
					? 'proposals-accepted-listed-now'
					: 'proposals-accepted-now';
				done = { text: t(said, { symbol }), listed: true };
			} else {
				await server.rejectProposal(proposal.id);
				done = { text: t('proposals-rejected-now', { symbol }), listed: false };
			}
		});
		deciding = null;
		// Decided here or by another member: the list shows who decided.
		if (session.installation?.member) refusal = (await session.attempt(read)) ?? refusal;
	}

	onMount(() => {
		void session.attempt(read).then((r) => (refusal = r));
	});
</script>

<svelte:head><title>{t('proposals-title')} · {t('app-name')}</title></svelte:head>

<h1 class="text-2xl font-semibold">{t('proposals-title')}</h1>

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
<!-- The notice-slot rule (F4): a decision's notice takes an empty slot, never the place of a
     refusal, which has its own. -->
<div role="status">
	{#if done}
		{#key done}
			<p
				tabindex="-1"
				{@attach focus}
				class="mt-4 rounded border border-primary bg-white px-4 py-3 text-sm font-medium wrap-anywhere"
			>
				{done.text}
				{#if done.listed}
					<a href="/watchlist" class="ml-1 text-primary underline">{t('proposals-see-watchlist')}</a>
				{/if}
			</p>
		{/key}
	{/if}
</div>

{#if found}
	<p class="mt-4 max-w-2xl">{t('proposals-explanation')}</p>
	{#if !found.may_decide}
		<p class="mt-2 max-w-2xl text-sm text-muted" data-may-not-decide>
			{t('proposals-may-not-decide')}
		</p>
	{/if}
	<p class="mt-4 text-sm text-muted">{t('proposals-zone', { zone })}</p>

	{#if found.proposals.length === 0}
		<p class="mt-6">{t('proposals-none')}</p>
	{:else}
		<ul class="mt-6 divide-y divide-line rounded-lg border border-line bg-white">
			{#each found.proposals as proposal (proposal.id)}
				<li class="px-4 py-3" data-proposal={proposal.symbol}>
					<div class="flex flex-wrap items-center gap-x-3 gap-y-1">
						<h2 class="font-mono font-medium wrap-anywhere">{proposal.symbol}</h2>
						<span class="text-sm text-muted" data-state>
							{t(`proposals-${proposal.decision?.kind ?? 'open'}`)}
						</span>
						{#if proposal.listed && !proposal.decision}
							<span class="rounded border border-primary px-2 text-sm text-primary" data-listed>
								{t('proposals-listed')}
							</span>
						{/if}
						<span class="mr-auto"></span>
						<!-- Button rules: a level that may not decide sees them grey, with the reason; while
						     one button works, the other waits with its reason. -->
						{#if !proposal.decision}
							<Button
								label={t('proposals-accept')}
								ariaLabel={t('proposals-accept-of', { symbol: proposal.symbol })}
								working={deciding?.id === proposal.id && deciding.accept}
								workingLabel={t('button-working')}
								reason={reason(proposal)}
								onclick={() => decide(proposal, true)}
								class="px-3 py-1 text-sm"
							/>
							<Button
								label={t('proposals-reject')}
								ariaLabel={t('proposals-reject-of', { symbol: proposal.symbol })}
								working={deciding?.id === proposal.id && !deciding.accept}
								workingLabel={t('button-working')}
								reason={reason(proposal)}
								onclick={() => decide(proposal, false)}
								class="px-3 py-1 text-sm"
							/>
						{/if}
					</div>
					<p class="mt-1 text-sm wrap-anywhere" data-proposed>
						{t(proposal.key.revoked ? 'proposals-by-revoked-key' : 'proposals-by-key', {
							date: shortMoment(proposal.proposed_at),
							name: proposal.key.name
						})}
					</p>
					{#if proposal.decision}
						<p class="mt-1 text-sm wrap-anywhere" data-decision>
							{t(`proposals-${proposal.decision.kind}-by`, {
								date: shortMoment(proposal.decision.at),
								name: proposal.decision.by
							})}
						</p>
					{/if}
					<details class="mt-2" open={!proposal.decision}>
						<summary class="w-fit cursor-pointer text-sm text-primary"
							>{t('proposals-agent-text')}</summary
						>
						<!-- A group, not a region: two proposals of one symbol would make two landmarks of
						     one name. -->
						<div
							role="group"
							class="mt-2 rounded border border-dashed border-line bg-surface px-3 py-2 text-sm"
							aria-label={t('proposals-agent-text-of', { symbol: proposal.symbol })}
							data-agent-text
						>
							<p class="text-muted">{t('proposals-untrusted')}</p>
							<dl class="mt-2 space-y-2">
								<div>
									<dt class="text-muted">{t('proposals-company-name')}</dt>
									<dd class="wrap-anywhere" data-company>{proposal.company_name}</dd>
								</div>
								<div>
									<dt class="text-muted">{t('proposals-text')}</dt>
									<dd class="whitespace-pre-wrap wrap-anywhere" data-text>{proposal.text}</dd>
								</div>
								<div>
									<dt class="text-muted">{t('proposals-sources')}</dt>
									<dd>
										<ul class="list-disc pl-5" data-links>
											{#each proposal.links as link, i (i)}
												<li class="wrap-anywhere">
													{#if web(link)}
														<a
															href={link}
															target="_blank"
															rel="noopener noreferrer nofollow"
															referrerpolicy="no-referrer"
															class="font-mono text-primary underline">{link}</a
														>
													{:else}<span class="font-mono">{link}</span>{/if}
												</li>
											{/each}
										</ul>
									</dd>
								</div>
							</dl>
						</div>
					</details>
				</li>
			{/each}
		</ul>
	{/if}
{/if}
