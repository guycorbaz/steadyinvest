<!-- Story 3.12 (E03-REQ-164, 166, 167) — the glossary: every term of a study in plain words, in the
     member's language, from the catalogue. Each term has its own anchor (its id), so that a help
     bubble links to it; on arrival at an anchor, the term's heading takes the focus, so that the
     keyboard and a screen reader start there. The sign-in gate of the layout keeps it to members. -->
<script lang="ts">
	import { page } from '$app/state';
	import { tick } from 'svelte';
	import { TERMS, type Term } from '#lib/glossary.ts';
	import { t } from '#lib/text.svelte.ts';

	const known = (id: string): id is Term => (TERMS as readonly string[]).includes(id);

	/** The heading of the term that the address names takes the focus. */
	function arrive(hash: string) {
		const id = decodeURIComponent(hash.slice(1));
		if (!known(id)) return;
		void tick().then(() => document.getElementById(`${id}-term`)?.focus());
	}

	// Each arrival at an anchor: from a bubble (a navigation), or from the list of terms (a change of
	// the hash alone, which the window says as well).
	$effect(() => arrive(page.url.hash));
</script>

<svelte:window onhashchange={() => arrive(location.hash)} />

<svelte:head><title>{t('glossary-title')} · {t('app-name')}</title></svelte:head>

<h1 class="text-2xl font-semibold">{t('glossary-title')}</h1>
<p class="mt-2 text-muted">{t('glossary-intro')}</p>

<nav aria-labelledby="glossary-contents" class="mt-6">
	<h2 id="glossary-contents" class="text-lg font-semibold">{t('glossary-contents')}</h2>
	<ul class="mt-2 flex flex-wrap gap-x-4 gap-y-1 text-sm">
		{#each TERMS as term (term)}
			<li><a href="#{term}" class="underline underline-offset-4">{t(`glossary-${term}`)}</a></li>
		{/each}
	</ul>
</nav>

<div class="mt-8 space-y-6">
	{#each TERMS as term (term)}
		<section id={term} aria-labelledby="{term}-term" class="glossary-term" data-term={term}>
			<h2 id="{term}-term" tabindex="-1" class="text-lg font-semibold">{t(`glossary-${term}`)}</h2>
			<p class="mt-1 max-w-prose">{t(`glossary-${term}-text`)}</p>
		</section>
	{/each}
</div>

<style>
	.glossary-term h2:focus-visible,
	.glossary-term h2:focus {
		outline: 2px solid var(--color-primary);
		outline-offset: 2px;
	}
</style>
