<!-- A button that may be inactive or working (owner's trial of 0.1.0-rc.2, E04-REQ-110 to 113).
     Inactive: `aria-disabled`, not disabled, so that the focus stays on it; grey, with its reason
     written beside it, which the title may repeat. Working: its label says so. In both, a choice
     does nothing. -->
<script lang="ts">
	type Props = {
		label: string;
		onclick?: () => unknown;
		/** Why it cannot act now; `null` while it can. */
		reason?: string | null;
		/** Its action is under way: it reads `workingLabel`. */
		working?: boolean;
		workingLabel?: string;
		filled?: boolean;
		type?: 'button' | 'submit';
		/** Its name for a screen reader while it is not working, when the label is not enough. */
		ariaLabel?: string;
		/** Another place that says more of it, such as a list of what blocks it. */
		describedby?: string;
		class?: string;
	};
	let {
		label,
		onclick,
		reason = null,
		working = false,
		workingLabel = label,
		filled = false,
		type = 'button',
		ariaLabel,
		describedby,
		class: extra = ''
	}: Props = $props();

	const id = $props.id();
	const inactive = $derived(working || reason !== null);
	const said = $derived(reason !== null && !working);
	const described = $derived(
		[said ? `${id}-reason` : '', describedby ?? ''].filter((d) => d !== '').join(' ') || undefined
	);

	function click(event: MouseEvent) {
		if (inactive) {
			event.preventDefault();
			return;
		}
		onclick?.();
	}
</script>

<button
	{type}
	class={[filled ? 'button-filled' : 'button', extra]}
	aria-disabled={inactive ? 'true' : undefined}
	aria-label={working ? undefined : ariaLabel}
	aria-describedby={described}
	title={said ? (reason ?? undefined) : undefined}
	data-working={working ? '' : undefined}
	onclick={click}>{working ? workingLabel : label}</button
>{#if said}<span id="{id}-reason" class="text-sm text-muted" data-reason>{reason}</span>{/if}
