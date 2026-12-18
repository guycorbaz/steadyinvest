<!-- E03-REQ-35 to 37 — a confirmed entry: Enter, Tab or leaving the field confirms it, Escape gives
     back the value before. A value that was not saved stays in its field until the member changes
     it or presses Escape. When the lock ends, the field stays, read-only, with what was typed in
     it, so that it can be copied (E03-REQ-58). -->
<script lang="ts">
	type How = 'enter' | 'leave';
	type Props = {
		id: string;
		/** The value saved, as the field shows it for typing. */
		value: string;
		/** Save the typed text; `false` when it was not saved. */
		confirm: (text: string, how: How) => Promise<boolean>;
		/** After Escape, once the value before is back. */
		onescape?: () => void;
		/** When the field is confirmed without a change: nothing is sent. */
		onsame?: (how: How) => void;
		/** The text that the field starts with, when a key opened it. */
		initial?: string;
		multiline?: boolean;
		label?: string;
		describedby?: string;
		autofocus?: boolean;
		/** Shown, never sent: the lock has ended. */
		readonly?: boolean;
		class?: string;
	};
	let {
		id,
		value,
		confirm,
		onescape,
		onsame,
		initial,
		multiline = false,
		label,
		describedby,
		autofocus = false,
		readonly = false,
		class: style = ''
	}: Props = $props();

	/** What the member typed and did not save yet; `null` shows the saved value. */
	// svelte-ignore state_referenced_locally
	let draft = $state<string | null>(initial ?? null);
	/** The text of the last attempt that failed: leaving the field does not send it again. */
	let failed: string | null = null;
	const shown = $derived(draft ?? value);
	// A value saved another way (Retry) that equals what was typed: nothing is left unsaved.
	$effect(() => {
		if (draft !== null && draft === value) {
			draft = null;
			failed = null;
		}
	});

	async function commit(how: How) {
		if (readonly) return;
		if (draft === null || draft === value) {
			draft = null;
			onsame?.(how);
			return;
		}
		if (how === 'leave' && draft === failed) return;
		const sent = draft;
		const saved = await confirm(sent, how);
		if (saved && draft === sent) draft = null;
		failed = saved ? null : sent;
	}

	function keydown(e: KeyboardEvent) {
		if (readonly) return;
		if (e.key === 'Escape') {
			e.preventDefault();
			draft = null;
			failed = null;
			onescape?.();
		} else if (e.key === 'Enter' && (!multiline || e.ctrlKey)) {
			e.preventDefault();
			commit('enter');
		}
	}

	function focus(node: HTMLElement) {
		if (!autofocus) return;
		node.focus();
		if (node instanceof HTMLInputElement) {
			const end = node.value.length;
			node.setSelectionRange(end, end);
		}
	}
</script>

{#if multiline}
	<textarea
		{id}
		class={style}
		value={shown}
		aria-label={label}
		aria-describedby={describedby}
		{readonly}
		oninput={(e) => (draft = e.currentTarget.value)}
		onkeydown={keydown}
		onblur={() => commit('leave')}
		use:focus
	></textarea>
{:else}
	<input
		{id}
		type="text"
		inputmode="decimal"
		autocomplete="off"
		class={style}
		value={shown}
		aria-label={label}
		aria-describedby={describedby}
		{readonly}
		oninput={(e) => (draft = e.currentTarget.value)}
		onkeydown={keydown}
		onblur={() => commit('leave')}
		use:focus
	/>
{/if}
