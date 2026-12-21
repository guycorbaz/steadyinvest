<!-- Story 3.12 (E03-REQ-163) — a text of the catalogue with its abbreviations marked: each one shows
     its full form on hover (`title`) and gives it to a screen reader as hidden words beside it, which
     every screen reader reads (the title alone is read unevenly); an option (a)–(d) is named in words
     right after it, and keeps the title only. No abbreviation takes the focus:
     some twenty on a study page would lengthen the keyboard path; the "?" of the same field and the
     glossary, both reached with Tab, spell them out. Used on visible headers, legends and rows,
     never on the accessible name of a figure or a control, which stays short. The space before the
     full form is in the expression: Svelte removes the whitespace at the start of a tag. -->
<script lang="ts">
	import { abbreviated } from './glossary.ts';
	import { shownAbbreviations } from './text.svelte.ts';

	let { text }: { text: string } = $props();

	const parts = $derived(abbreviated(text, shownAbbreviations()));
</script>

{#each parts as part, i (i)}{#if part.full}<abbr title={part.full} data-abbr>{part.text}</abbr
		>{#if part.spoken}<span class="sr-only">{` (${part.full})`}</span>{/if}{:else}{part.text}{/if}{/each}
