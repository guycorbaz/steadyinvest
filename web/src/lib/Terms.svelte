<!-- Story 3.12 (E03-REQ-163) — a text of the catalogue with its abbreviations marked: each one shows
     its full form on hover (`title`). A screen reader hears it once per section: the first
     abbreviation of its kind inside a `TermsScope` is followed by its full form in hidden words; the
     later ones, and those with `speak={false}` (table headers, the P/E chart), keep the title only.
     The title stays where the hidden words are spoken, for the pointer: NVDA and VoiceOver do not
     read an abbreviation's title, and JAWS only with « expand abbreviations » turned on, so the full
     form is not heard twice by default. An option (a)–(d) is named in words right after it, and
     keeps the title only. No abbreviation takes the focus: some twenty on a study page would
     lengthen the keyboard path; the "?" of the same field and the glossary, both reached with Tab,
     spell them out. Never on the accessible name of a figure or a control, which stays short. The
     space before the full form is in the expression: Svelte removes the whitespace at the start of
     a tag. -->
<script lang="ts">
	import { getContext, onDestroy } from 'svelte';
	import { abbreviated, TERMS_SCOPE, type Spoken } from './glossary.ts';
	import { shownAbbreviations } from './text.svelte.ts';

	let { text, speak = true }: { text: string; speak?: boolean } = $props();

	/** The abbreviations already spoken in this section, each with the instance that speaks it. */
	const scope = getContext<Spoken | undefined>(TERMS_SCOPE);
	const me = Symbol('terms');

	/** Whether this instance speaks the full form of `short`: the first one of the section does. */
	function speaks(short: string): boolean {
		if (!speak) return false;
		if (!scope) return true;
		const owner = scope.get(short);
		if (owner === undefined) scope.set(short, me);
		return owner === undefined || owner === me;
	}

	onDestroy(() => {
		for (const [short, owner] of scope ?? []) if (owner === me) scope!.delete(short);
	});

	const parts = $derived.by(() => {
		// Within this text too, only the first occurrence of an abbreviation is spoken.
		const here = new Set<string>();
		return abbreviated(text, shownAbbreviations()).map((p) => {
			const first = p.full !== undefined && !here.has(p.text);
			if (p.full !== undefined) here.add(p.text);
			return { ...p, spoken: first && p.spoken === true && speaks(p.text) };
		});
	});
</script>

{#each parts as part, i (i)}{#if part.full}<abbr title={part.full} data-abbr>{part.text}</abbr
		>{#if part.spoken}<span class="sr-only">{` (${part.full})`}</span>{/if}{:else}{part.text}{/if}{/each}
