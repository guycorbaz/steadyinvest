<!-- Epic 7, story 5 (E07-REQ-70 to 75) — the values that agents propose for one judgment, under it
     in the judgments panel: one line each, a disclosure with the value in use, what the study held
     when the agent read it, and the agent's text. The text and the links are the agent's: untrusted,
     shown as plain text, never as markup. Only the member who holds the edit hand accepts, as their own
     entry; any member who works on studies rejects. On a phone the proposals are for reading. -->
<script lang="ts">
	import Button from '#lib/Button.svelte';
	import type * as server from '#lib/commands.ts';
	import { shortMoment, t } from '#lib/text.svelte.ts';

	type Props = {
		/** The judgment's name, as the panel shows it. */
		name: string;
		proposals: server.JudgmentProposal[];
		/** The value in use, as the study holds it now. */
		now: string | null;
		/** A value as the panel shows it: with its unit. */
		show: (value: string | null, currency: string | null) => string;
		/** This tab holds the edit hand. */
		editing: boolean;
		/** Another member holds the edit hand: their name. */
		heldBy: string | null;
		/** The member's level lets them decide. */
		mayDecide: boolean;
		/** The proposal under way, and by which button. */
		working: { id: string; accept: boolean } | null;
		onaccept: (proposal: server.JudgmentProposal) => void;
		onreject: (proposal: server.JudgmentProposal) => void;
	};
	let { name, proposals, now, show, editing, heldBy, mayDecide, working, onaccept, onreject }: Props =
		$props();

	/** Two exact decimals, written with or without trailing zeros, are the same value. */
	const plain = (v: string | null) =>
		v == null ? null : v.includes('.') ? v.replace(/0+$/, '').replace(/\.$/, '') : v;
	const web = (link: string) => /^https?:\/\//i.test(link);

	const busy = (p: server.JudgmentProposal) => working !== null && working.id === p.id;
	function acceptReason(p: server.JudgmentProposal): string | null {
		if (!mayDecide) return t('button-reason-read-only');
		if (heldBy) return t('button-reason-held', { name: heldBy });
		if (!editing) return t('button-reason-edit-first');
		return working && !busy(p) ? t('button-reason-wait') : null;
	}
	function rejectReason(p: server.JudgmentProposal): string | null {
		if (!mayDecide) return t('button-reason-read-only');
		return working && !busy(p) ? t('button-reason-wait') : null;
	}
</script>

{#each proposals as p (p.id)}
	{@const value = show(p.value, p.currency)}
	<dd
		class="col-span-3 max-sm:col-span-2 lg:col-span-2 text-sm"
		data-judgment-proposal={p.field}
		data-proposal-id={p.id}
	>
		<details class="rounded border border-dashed border-line bg-surface px-2 py-1">
			<summary class="cursor-pointer text-primary wrap-anywhere">
				{t('study-proposal-mark', { value, name: p.key.name })}
			</summary>
			<div class="mt-1 space-y-1">
				<p data-value-now>{t('study-proposal-value-now', { value: show(now, p.currency) })}</p>
				{#if plain(p.value_then) !== plain(now)}
					<p data-changed>
						{p.value_then == null
							? t('study-proposal-changed-from-none', { version: p.study_version })
							: t('study-proposal-changed', {
									then: show(p.value_then, p.currency),
									version: p.study_version
								})}
					</p>
				{/if}
				<p class="text-muted wrap-anywhere">
					{t(p.key.revoked ? 'proposals-by-revoked-key' : 'proposals-by-key', {
						date: shortMoment(p.proposed_at),
						name: p.key.name
					})}
				</p>
				<!-- A group, not a region: several proposals of one judgment would make landmarks of one
				     name. -->
				<div
					role="group"
					class="rounded border border-line bg-white px-2 py-1"
					aria-label={t('proposals-agent-text-of', { symbol: name })}
					data-agent-text
				>
					<p class="font-medium">{t('proposals-agent-text')}</p>
					<p class="text-muted">{t('proposals-untrusted')}</p>
					<p class="mt-1 whitespace-pre-wrap wrap-anywhere" data-text>{p.text}</p>
					{#if p.links.length > 0}
						<ul class="mt-1 list-disc pl-5" data-links>
							{#each p.links as link, i (i)}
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
					{/if}
				</div>
				<!-- Button rules: grey with the reason beside it while a button cannot act; on a phone
				     the proposals are for reading (E03-REQ-116). -->
				<div class="flex flex-wrap items-start gap-2 pt-1 max-sm:hidden">
					<Button
						label={t('study-proposal-accept')}
						ariaLabel={t('study-proposal-accept-of', { value, judgment: name })}
						working={busy(p) && working?.accept === true}
						workingLabel={t('button-working')}
						reason={acceptReason(p)}
						onclick={() => onaccept(p)}
						class="px-2 py-0.5 text-sm"
					/>
					<Button
						label={t('study-proposal-reject')}
						ariaLabel={t('study-proposal-reject-of', { value, judgment: name })}
						working={busy(p) && working?.accept === false}
						workingLabel={t('button-working')}
						reason={rejectReason(p)}
						onclick={() => onreject(p)}
						class="px-2 py-0.5 text-sm"
					/>
				</div>
			</div>
		</details>
	</dd>
{/each}
