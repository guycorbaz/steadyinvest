<!-- Story 3.12 (E03-REQ-163) — one section for the abbreviations of `Terms`: inside it, a screen
     reader hears the full form of each abbreviation once, at its first occurrence. -->
<script lang="ts">
	import { setContext, type Snippet } from 'svelte';
	import { TERMS_SCOPE, type Spoken } from './glossary.ts';

	let { children }: { children: Snippet } = $props();
	setContext<Spoken>(TERMS_SCOPE, new Map());
</script>

{@render children()}
